use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

use ceteris_app::a11y;
use ceteris_app::bench::Bench;
use ceteris_app::caches::{self, Offer};
use ceteris_app::camera::Camera;
use ceteris_app::chunks::Chunks;
use ceteris_app::clock::{self, Clock};
use ceteris_app::commands::{self, Command};
use ceteris_app::comparison;
use ceteris_app::credits::pack_credits;
use ceteris_app::diffmap::{self, Cell};
use ceteris_app::econ::{self, View};
use ceteris_app::effects::{self, Job, Pairing, Request};
use ceteris_app::fan;
use ceteris_app::files::{self, Autosave, Document};
use ceteris_app::fill::Fill;
use ceteris_app::freight::{Costs, Freight};
use ceteris_app::halt;
use ceteris_app::inspect;
use ceteris_app::labels::Anchors;
use ceteris_app::map::{Layer, Map, Picked, Style};
use ceteris_app::modes::{self, Mode};
use ceteris_app::pedia;
use ceteris_app::session::Session;
use ceteris_app::settings::Settings;
use ceteris_app::setup;
use ceteris_app::sim::{Halt, Runner};
use ceteris_app::strings::tr;
use ceteris_app::web::{Counties, Disputed, Provinces};
use ceteris_app::why;
use ceteris_app::workbench::{self, Host, Open, Snapshot};
use ceteris_app::zone;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_run::branch::Thinning;
use ceteris_run::ensemble::register_priors;
use ceteris_run::store::ChunkStore;
use ceteris_run::{Scenario, Workbench};
use slint::platform::Key;
use slint::{Color, Model, ModelRc, VecModel};

slint::include_modules!();
include!(concat!(env!("OUT_DIR"), "/strings.rs"));

/// The strings bundle for `CETERIS_LOCALE` (`en` when unset; `pseudo` for the pseudo-locale).
fn locale() -> Result<std::rc::Rc<ceteris_app::strings::Bundle>, String> {
    let name = std::env::var("CETERIS_LOCALE").unwrap_or_else(|_| "en".into());
    ceteris_app::strings::set_locale(&name)?;
    ceteris_app::strings::Bundle::new(&name).map(std::rc::Rc::new)
}

/// `$CETERIS_PACK`; else a pack of this build's format under the workspace root (the
/// repository's `data/packs/2000`, or in a download the fuller pack built into the per-user
/// folder); else the prebuilt pack shipped with the app (`pack/` beside it or in the bundle's
/// `Resources`, RFCs 0333 and 0404); else the root's pack, which setup builds or rebuilds.
fn pack_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CETERIS_PACK") {
        return dir.into();
    }
    let built = ceteris_pack::build::default_out(&ceteris_pack::sources::workspace_root())
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/packs/2000"));
    if pack_format(&built).as_deref() == Some(ceteris_geo::pack::PACK_FORMAT) {
        return built;
    }
    ceteris_pack::install::shipped("pack")
        .filter(|dir| dir.is_dir())
        .unwrap_or(built)
}

/// The format of the pack in `dir`, None when there is no readable pack.
fn pack_format(dir: &Path) -> Option<String> {
    ceteris_geo::pack::format_of(dir).ok()
}

/// The economy's inputs from the pack, at its calibrated steady state when it has one.
fn inputs(dir: &Path) -> Result<Arc<EconInputs>, String> {
    let pack = ceteris_geo::pack::Pack::load(dir, &ceteris_geo::graph::TransportParams::default())
        .map_err(|e| tr("economy-not-loaded", &[("error", &e.to_string())]))?;
    let mut inputs = EconInputs::from_pack(&pack, dir)
        .map_err(|e| tr("economy-not-loaded", &[("error", &e.to_string())]))?;
    let trade = inputs.trade_params();
    if ceteris_econ::world::drop_stale_calibration(&mut inputs, &EconParams::default(), &trade) {
        eprintln!(
            "the pack's calibrated steady state does not match this build; starting from the \
             data state (recalibrate the pack to use it)"
        );
    }
    Ok(Arc::new(inputs))
}

fn world(inputs: Arc<EconInputs>) -> Sim<EconWorld> {
    let trade = inputs.trade_params();
    EconWorld::sim(inputs, EconParams::default(), trade)
}

/// The econ world of the pack.
fn econ(dir: &Path) -> Result<Sim<EconWorld>, String> {
    inputs(dir).map(world)
}

/// The build a branch session runs on: this engine, the pack's hash (ADR 0439) and its origin
/// year (ADR 0813).
#[derive(Clone)]
struct Build {
    pack: PathBuf,
    engine: String,
    pack_hash: String,
    year: u32,
}

/// The branch session for `scenario` (None for a new one with a single root branch), pinned to
/// this build. A scenario made with another engine or pack does not run: it opens read-only
/// and the banner names both builds (ADR 0440). One whose start year is not the pack's is
/// refused (ADR 0813). The economy loads once, on the first session that runs.
fn branch_session(
    build: &Build,
    economy: &OnceLock<Arc<EconInputs>>,
    scenario: Option<Scenario>,
) -> Result<Session, String> {
    let Build {
        pack,
        engine,
        pack_hash,
        year,
    } = build;
    if scenario.as_ref().is_some_and(|s| s.branches.is_empty()) {
        return Err(tr("scenario-no-branch", &[]));
    }
    if let Some(Err(m)) = scenario.as_ref().map(|s| s.check_year(*year)) {
        return Err(tr(
            "scenario-wrong-year",
            &[
                ("start", &m.start_year.to_string()),
                ("pack", &m.pack_year.to_string()),
            ],
        ));
    }
    let scenario = match scenario {
        Some(mut s) => match s.pin(engine, pack_hash) {
            Ok(()) => s,
            Err(m) => return Ok(Session::read_only(s, m.to_string())),
        },
        None => ceteris_run::commands::new_scenario(
            pack_hash,
            *year,
            engine,
            ceteris_run::commands::default_seeds(),
        ),
    };
    let seed = Seed(
        *scenario
            .seeds
            .first()
            .ok_or_else(|| tr("scenario-no-seed", &[]))?,
    );
    let inputs = match economy.get() {
        Some(i) => i.clone(),
        None => {
            let loaded = inputs(pack)?;
            economy.get_or_init(|| loaded).clone()
        }
    };
    let root = workbench::cache_root(engine);
    // Opened once here so a store that cannot open is reported; the closure reopens it per fork.
    ChunkStore::open(&root, engine).map_err(|e| e.to_string())?;
    // A branch runs as the CLI's member of its seed (RFC 0517): the draws and replay's events
    // are checked here, so a failure is reported, and are the same in every rebuild.
    let base = (EconParams::default(), inputs.trade_params());
    let priors = register_priors();
    member_sim(&inputs, &base, &priors, seed.0).map_err(effects::member_error)?;
    inputs
        .union_entry_edits(scenario.replay)
        .map_err(|e| e.to_string())?;
    let engine = engine.clone();
    Ok(Session::new(scenario, move |s| {
        let store = ChunkStore::open(&root, &engine).expect("opened above");
        let replay = inputs
            .union_entry_edits(s.replay)
            .expect("checked above: the app keeps the scenario's replay choice");
        let (inputs, base, priors) = (inputs.clone(), base.clone(), priors.clone());
        Workbench::new(
            s,
            seed,
            move |seed| member_sim(&inputs, &base, &priors, seed.0).expect("checked above"),
            ceteris_econ::edit::workbench_apply,
            store,
        )
        .with_replay(replay)
    }))
}

/// The window title's document part: the file name, with a star while unsaved.
fn document_title(doc: &Document) -> String {
    match (doc.scenario.is_some(), doc.dirty()) {
        (false, _) => String::new(),
        (true, true) => format!("*{}", doc.name()),
        (true, false) => doc.name(),
    }
}

/// The document the app starts on: the scenario file named by `CETERIS_SCENARIO`, else the
/// unsaved work a session that did not end cleanly left in the autosave ring, else the last
/// scenario of the settings (#789), else a new one.
fn first_document(
    app: &AppWindow,
    autosave: Option<&Autosave>,
    settings: Option<&Settings>,
) -> Open {
    if let Some(file) = std::env::var_os("CETERIS_SCENARIO").map(PathBuf::from) {
        match files::read_scenario(&file) {
            Ok(s) => {
                return Open {
                    scenario: Some(s),
                    path: Some(file),
                    ..Open::default()
                };
            }
            Err(e) => app.set_error(e.into()),
        }
        return Open::default();
    }
    match autosave.map(Autosave::pending) {
        Some(Ok(Some((scenario, entry)))) => {
            let name = entry
                .source
                .as_deref()
                .and_then(Path::file_name)
                .map_or_else(
                    || tr("scenario-untitled", &[]),
                    |n| n.to_string_lossy().into_owned(),
                );
            app.set_error(tr("autosave-restored", &[("name", &name)]).into());
            Open {
                scenario: Some(scenario),
                path: entry.source,
                restored: true,
                at: Some((entry.branch, entry.cursor)),
            }
        }
        Some(Err(e)) => {
            app.set_error(tr("autosave-unreadable", &[("error", &e.to_string())]).into());
            Open::default()
        }
        _ => match settings.map(Settings::last_scenario) {
            Some(Ok(Some(file))) => match files::read_scenario(&file) {
                Ok(s) => Open {
                    scenario: Some(s),
                    path: Some(file),
                    ..Open::default()
                },
                Err(e) => {
                    app.set_error(tr("scenario-last-failed", &[("error", &e.to_string())]).into());
                    Open::default()
                }
            },
            Some(Err(e)) => {
                app.set_error(e.into());
                Open::default()
            }
            _ => Open::default(),
        },
    }
}

/// Keeps the open document's file as the last scenario in the settings.
fn remember(settings: Option<&mut Settings>, doc: &Document, app: &AppWindow) {
    if let (Some(settings), Some(path)) = (settings, doc.path.as_deref())
        && let Err(e) = settings.set_last_scenario(path)
    {
        app.set_error(tr("settings-error", &[("error", &e.to_string())]).into());
    }
}

fn scenario_dialog(doc: &Document) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().add_filter(tr("scenario-filter", &[]), &["toml"]);
    match doc.path.as_deref().and_then(Path::parent) {
        Some(dir) => dialog.set_directory(dir),
        None => dialog,
    }
}

/// Saves the document to its file, or to one the user picks when it has none or `pick`; false
/// if the user cancelled or the write failed (the banner says why).
fn save(state: &Rc<RefCell<State>>, app: &AppWindow, pick: bool) -> bool {
    let (path, dialog, name) = {
        let s = state.borrow();
        (s.doc.path.clone(), scenario_dialog(&s.doc), s.doc.name())
    };
    let path = match path.filter(|_| !pick) {
        Some(p) => p,
        None => match dialog
            .set_file_name(format!("{}.toml", name.trim_end_matches(".toml")))
            .save_file()
        {
            Some(p) => p,
            None => return false,
        },
    };
    let mut guard = state.borrow_mut();
    let s = &mut *guard;
    let result = s
        .doc
        .save(&path)
        .and_then(|()| s.autosave.as_mut().map_or(Ok(()), |a| a.record(&s.doc)));
    app.set_document(document_title(&s.doc).into());
    match result {
        Ok(()) => true,
        Err(e) => {
            app.set_error(e.into());
            false
        }
    }
}

/// Asks to save unsaved changes before they would be lost; false if the user cancelled.
fn settle(state: &Rc<RefCell<State>>, app: &AppWindow) -> bool {
    let (dirty, name) = {
        let s = state.borrow();
        (s.doc.dirty(), s.doc.name())
    };
    if !dirty {
        return true;
    }
    let (yes, no) = (tr("dialog-save", &[]), tr("dialog-dont-save", &[]));
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title(tr("dialog-unsaved", &[]))
        .set_description(tr("dialog-unsaved-question", &[("name", &name)]))
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(
            yes.clone(),
            no.clone(),
            tr("dialog-cancel", &[]),
        ))
        .show();
    match answer {
        rfd::MessageDialogResult::Custom(c) if c == yes => save(state, app, false),
        rfd::MessageDialogResult::Custom(c) if c == no => true,
        rfd::MessageDialogResult::Yes => save(state, app, false),
        rfd::MessageDialogResult::No => true,
        _ => false,
    }
}

/// The File menu (ADR 0211): New, Open, Save, Save As, and Re-simulate for a scenario from
/// another build (ADR 0440).
fn file_command(state: &Rc<RefCell<State>>, app: &AppWindow, cmd: Command) {
    let open = |o: Open| state.borrow().branches.open(o);
    match cmd {
        Command::FileNew => {
            if settle(state, app) {
                open(Open::default());
            }
        }
        Command::FileOpen => {
            if !settle(state, app) {
                return;
            }
            let dialog = scenario_dialog(&state.borrow().doc);
            let Some(path) = dialog.pick_file() else {
                return;
            };
            match files::read_scenario(&path) {
                Ok(s) => open(Open {
                    scenario: Some(s),
                    path: Some(path),
                    ..Open::default()
                }),
                Err(e) => app.set_error(e.into()),
            }
        }
        Command::FileSave => {
            save(state, app, false);
        }
        Command::FileSaveAs => {
            save(state, app, true);
        }
        Command::FileResimulate => {
            let (scenario, source, dialog, build) = {
                let s = state.borrow();
                let Some(scenario) = s.doc.scenario.clone().filter(|_| s.doc.read_only.is_some())
                else {
                    app.set_error(tr("resimulate-same-build", &[]).into());
                    return;
                };
                (
                    scenario,
                    s.doc.path.clone(),
                    scenario_dialog(&s.doc),
                    s.build.clone(),
                )
            };
            let stem = source.as_deref().and_then(Path::file_stem).map_or_else(
                || tr("scenario-file-stem", &[]),
                |n| n.to_string_lossy().into_owned(),
            );
            let Some(path) = dialog
                .set_file_name(format!("{stem}-{}.toml", build.engine.replace('+', "-")))
                .save_file()
            else {
                return;
            };
            if source.as_deref() == Some(path.as_path()) {
                app.set_error(tr("resimulate-new-file", &[]).into());
                return;
            }
            let copy = scenario.resimulated(&build.engine, &build.pack_hash);
            match files::write_atomic(&path, &copy.to_toml()) {
                Ok(()) => open(Open {
                    scenario: Some(copy),
                    path: Some(path),
                    ..Open::default()
                }),
                Err(e) => app.set_error(e.into()),
            }
        }
        _ => {}
    }
}

/// Requests a redraw from any thread.
fn waker(app: &AppWindow) -> impl Fn() + Send + 'static {
    let weak = app.as_weak();
    move || {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            weak.upgrade().inspect(|a| a.window().request_redraw());
        });
    }
}

/// The keymap's name for a key event's text (0188).
/// Opens the pedia panel at page `id`, or at the term index for `None`.
fn show_pedia(app: &AppWindow, id: Option<&str>) {
    let Some(v) = pedia::view(id) else { return };
    app.set_pedia_title(v.title.into());
    app.set_pedia_body(v.body.into());
    app.set_pedia_source(v.source.into());
    let links = v
        .links
        .into_iter()
        .map(|(label, page)| PediaLink {
            label: label.into(),
            page: page.into(),
        })
        .collect();
    app.set_pedia_links(model(links));
    app.set_pedia_open(true);
}

fn key_name(text: &str) -> String {
    let named = [
        (Key::Space, "Space"),
        (Key::F1, "F1"),
        (Key::F5, "F5"),
        (Key::F10, "F10"),
    ];
    named
        .iter()
        .find(|(key, _)| text.chars().eq(std::iter::once(char::from(*key))))
        .map_or_else(|| text.to_owned(), |(_, name)| (*name).to_owned())
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

/// Brings `model` to `rows`, changing only rows that differ, so Slint keeps the items of
/// unchanged rows.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let n = model.row_count();
    for (i, row) in rows.iter().enumerate().take(n) {
        if model.row_data(i).as_ref() != Some(row) {
            model.set_row_data(i, row.clone());
        }
    }
    for i in (rows.len()..n).rev() {
        model.remove(i);
    }
    for row in rows.into_iter().skip(n) {
        model.push(row);
    }
}

/// The fills and their chunks, built on a worker while the window starts.
type Prepared = (
    Arc<Fill>,
    Option<Arc<Fill>>,
    Option<Fill>,
    JoinHandle<(Chunks, Option<Chunks>)>,
);

struct State {
    /// Taken when the map uploads them.
    fills: Option<Prepared>,
    provinces: Provinces,
    counties: Option<Counties>,
    disputed: Option<Disputed>,
    /// Built on a worker; labels show once they arrive.
    anchors: Option<Anchors>,
    anchoring: Option<JoinHandle<Anchors>>,
    labels: Rc<VecModel<MapLabel>>,
    /// The camera and viewport the labels were placed for.
    labelled: Option<(Camera, [f64; 2])>,
    style: Style,
    map: Option<Map>,
    camera: Option<Camera>,
    viewport: [f64; 2],
    scale_factor: f64,
    /// The UI scale setting (ADR 0221), on top of the OS scale factor.
    ui_scale: f64,
    /// Requested and in-flight picks; `true` for a click, `false` for a hover.
    pick: Option<([u32; 2], bool)>,
    picking: Option<bool>,
    mode: Mode,
    /// Province colours waiting for the next frame's upload, for the presented tick and the
    /// next one.
    fill: Option<Vec<[u8; 4]>>,
    next_fill: Option<Vec<[u8; 4]>>,
    /// Province, county and disputed area.
    selected: Option<(u32, Option<u32>, Option<u32>)>,
    freight: Freight,
    costs: Option<Costs>,
    bench: Option<Bench>,
    runner: Runner<View>,
    /// The branch session's thread; its snapshots fill the branch manager.
    branches: Host,
    /// The open scenario as last published, and where it was saved.
    doc: Document,
    autosave: Option<Autosave>,
    settings: Option<Settings>,
    /// Other builds' branch caches offered for deletion at start (#796).
    cache_offer: Option<Offer>,
    /// The thinning of the branch store on offer, and whether the user put it off for this
    /// run of the app (ADR 0212, #838).
    thin_offer: Option<Thinning>,
    thin_declined: bool,
    build: Build,
    /// The issue URL and bundle folder of the halt on show.
    halt: Option<(String, PathBuf)>,
    clock: Clock,
    /// The presented tick's view and the next one, once published.
    current: Option<View>,
    next: Option<View>,
    /// A step waiting for the next view.
    stepping: bool,
    last_frame: Option<Instant>,
    /// The branch and cursor the map last followed.
    followed: Option<(String, u32)>,
    /// The branch against its parent at the branch cursor, the effects job, the last request
    /// sent to it and its newest result (W2).
    pairing: Option<Pairing>,
    cursor: u32,
    effects: Job<Request, effects::Diff>,
    /// The why panel's job, its last request and newest result (W4).
    why: Job<why::Request, why::Why>,
    why_requested: Option<why::Request>,
    why_result: Option<why::Why>,
    /// The equilibrium comparison's job, its last request and newest result (#1147).
    comparison: Job<comparison::Request, comparison::Comparison>,
    comparison_requested: Option<comparison::Request>,
    comparison_result: Option<comparison::Comparison>,
    requested: Option<Request>,
    diff: Option<effects::Diff>,
}

impl State {
    /// Places the labels for the current camera unless they already are; true if they moved.
    /// Called where the camera changes, so labels and map show the same frame.
    fn place_labels(&mut self) -> bool {
        let (Some(camera), Some(anchors)) = (self.camera, self.anchors.as_ref()) else {
            return false;
        };
        let viewport = self.viewport;
        if self.labelled == Some((camera, viewport)) {
            return false;
        }
        zone!("labels");
        self.labelled = Some((camera, viewport));
        let em = 12.0 * self.scale_factor * self.ui_scale;
        let k = self.scale_factor as f32;
        let placed = anchors
            .place(&camera, viewport, em)
            .into_iter()
            .map(|l| MapLabel {
                text: l.text.into(),
                x: l.at[0] as f32 / k,
                y: l.at[1] as f32 / k,
                country: l.country,
            })
            .collect();
        sync(&self.labels, placed);
        true
    }

    fn physical(&self, x: f32, y: f32) -> [f64; 2] {
        [
            f64::from(x) * self.scale_factor,
            f64::from(y) * self.scale_factor,
        ]
    }

    fn request_pick(&mut self, at: [f64; 2], click: bool) {
        // A click is never replaced by a hover.
        if click || !self.pick.is_some_and(|(_, c)| c) {
            self.pick = Some((at.map(|v| v as u32), click));
        }
    }

    fn costs(&self) -> Option<&Costs> {
        self.costs.as_ref()
    }

    /// The difference-map request for the current mode and branch cursor, when it is on.
    fn difference(&self, app: &AppWindow) -> Option<Request> {
        (app.get_difference() && self.mode.moves()).then_some(())?;
        Some(Request {
            pairing: self.pairing.clone()?,
            mode: self.mode,
            ticks: self.cursor,
            provinces: self.provinces.len(),
        })
    }

    /// The why-panel request for the picked province of the difference map on show.
    fn why_request(&self, app: &AppWindow) -> Option<why::Request> {
        let r = self.difference(app)?;
        let (p, _, _) = self.selected?;
        Some(why::Request {
            pairing: r.pairing,
            mode: r.mode,
            ticks: r.ticks,
            provinces: r.provinces,
            province: p as usize,
        })
    }

    /// The difference map for `request` once the job has it; until then, a request to the job
    /// and an empty map saying what runs.
    fn paint_difference(&mut self, request: Request) -> modes::Painted {
        let p = &request.pairing;
        let title = tr(
            "effects-minus",
            &[("branch", &p.branch), ("baseline", &p.baseline)],
        );
        if let Some(d) = self.diff.as_ref().filter(|d| d.request == request) {
            let cells: Vec<Option<Cell>> = d
                .effects
                .iter()
                .map(|e| {
                    e.map(|e| Cell {
                        mean: e.interval.mean,
                        sign_share: e.sign_share,
                    })
                })
                .collect();
            let mut painted = diffmap::paint(
                &cells,
                &tr("diff-title", &[("series", &d.title), ("pair", &title)]),
                &d.unit,
            );
            painted.note = tr(
                "diff-run-note",
                &[
                    ("note", &painted.note),
                    ("tick", &request.ticks.to_string()),
                    ("members", &p.seeds.len().to_string()),
                ],
            );
            return painted;
        }
        let note = tr(
            "diff-running",
            &[
                ("members", &p.seeds.len().to_string()),
                ("tick", &request.ticks.to_string()),
            ],
        );
        if self.requested.as_ref() != Some(&request) {
            self.effects.send(request.clone());
            self.requested = Some(request);
        }
        modes::Painted {
            title,
            fill: vec![[0x9a, 0x9a, 0x96, 255]; self.provinces.len()],
            legend: Vec::new(),
            note,
        }
    }

    /// Recolours the map for the current mode and refreshes the legend.
    fn paint(&mut self, app: &AppWindow) {
        zone!("paint");
        let costs = (self.mode == Mode::Cost)
            .then(|| self.costs().map(|c| &c.cost[..]))
            .flatten();
        let difference = self.difference(app);
        let painted = match difference.clone() {
            Some(request) => self.paint_difference(request),
            None => modes::paint(self.mode, &self.provinces, costs, self.current.as_ref()),
        };
        if difference.is_some() {
            self.next_fill = None;
        } else if self.mode.moves() {
            self.next_fill = self
                .next
                .as_ref()
                .map(|next| modes::paint(self.mode, &self.provinces, None, Some(next)).fill);
        }
        app.set_legend_title(painted.title.into());
        app.set_legend_note(painted.note.into());
        app.set_legend(model(
            painted
                .legend
                .into_iter()
                .map(|item| {
                    let [r, g, b] = item.colour;
                    LegendItem {
                        colour: Color::from_rgb_u8(r, g, b),
                        label: item.label.into(),
                    }
                })
                .collect(),
        ));
        self.fill = Some(painted.fill);
        self.style.disputed = self.mode == Mode::Political;
        self.style.origin = (self.mode == Mode::Cost)
            .then(|| self.costs().map(|c| c.origin))
            .flatten();
        app.window().request_redraw();
    }

    fn inspect(&self, app: &AppWindow) {
        let Some((p, county, disputed)) = self.selected else {
            app.set_inspector_open(false);
            return;
        };
        let mut rows = inspect::rows(
            &self.provinces,
            p as usize,
            self.counties.as_ref(),
            county,
            self.costs(),
        );
        if let (Some(k), Some(d)) = (disputed, &self.disputed) {
            rows.extend(inspect::disputed(d, k as usize));
        }
        if let Some(v) = &self.current
            && let Some(i) = v.province(p)
        {
            rows.extend(inspect::economy(v, i, &clock::date(v.tick, 0)));
        }
        let place = &self.provinces.name[p as usize];
        let mut figures = Vec::new();
        if let Some(request) = self.difference(app)
            && let Some(d) = self.diff.as_ref().filter(|d| d.request == request)
        {
            rows.extend(effects::rows(d, p as usize));
            figures.extend(Self::fan_figures(d, p as usize, place));
        }
        app.set_inspector_figures(model(figures));
        self.show_why(app);
        app.set_inspector_title(place.clone().into());
        app.set_inspector(model(
            rows.into_iter()
                .map(|r| Row {
                    key: r.key.into(),
                    value: r.value.into(),
                    number: r.number,
                    heading: r.heading,
                })
                .collect(),
        ));
        app.set_inspector_open(true);
    }

    fn picked(&mut self, app: &AppWindow, picked: Picked, click: bool) {
        if !click {
            self.style.hover = picked.province;
            let status = describe(
                &self.provinces,
                self.counties.as_ref(),
                self.disputed.as_ref(),
                picked,
            );
            app.set_status(status.into());
            return;
        }
        let Some(p) = picked.province else { return };
        self.selected = Some((p, picked.county, picked.disputed));
        self.style.selected = Some(p);
        if self.mode == Mode::Cost {
            self.freight.request(p);
        }
        self.inspect(app);
    }
}

impl State {
    /// Takes views from the ring, advances the clock and shows the date (ADR 0208).
    fn present(&mut self, app: &AppWindow) {
        zone!("present");
        let now = Instant::now();
        let seconds = self
            .last_frame
            .replace(now)
            .map_or(0.0, |t| now.duration_since(t).as_secs_f64());
        self.show_branches(app);
        self.show_difference(app);
        self.show_why_result(app);
        self.show_comparison_result(app);
        let mut changed = self.pull(app);
        let mut crossed = self.clock.advance(seconds, self.next.is_some());
        if self.stepping && self.next.is_some() {
            self.stepping = false;
            self.clock.step();
            crossed = true;
        }
        if crossed {
            self.current = self.next.take();
            self.pull(app);
            changed = true;
        }
        if changed && (self.mode.moves() || crossed) {
            self.paint(app);
        }
        if crossed && self.selected.is_some() {
            self.inspect(app);
        }
        // Reduced motion (RFC 0397): the map recolours at the tick, with no ease between ticks.
        self.style.mix = if self.mode.moves()
            && self.next.is_some()
            && self.difference(app).is_none()
            && !app.global::<Tokens>().get_reduced_motion()
        {
            self.clock.fraction as f32
        } else {
            0.0
        };
        let ready = self.current.is_some();
        app.set_running(ready);
        let date = if ready {
            self.clock.date()
        } else {
            tr("economy-loading", &[])
        };
        if app.get_date() != date.as_str() {
            app.set_date(date.into());
        }
        app.set_tick(self.current.as_ref().map_or(0, |v| v.tick as i32));
        app.set_playing(self.clock.playing);
        app.set_speed(i32::from(self.clock.speed));
        app.set_sim_bound(self.clock.sim_bound);
        if self.clock.playing {
            app.window().request_redraw();
        }
    }

    /// Asks before thinning a branch store over its budget, at most until the user puts it off,
    /// and reports what an accepted thinning freed (ADR 0212, #838).
    fn offer_thinning(&mut self, app: &AppWindow, plan: Option<Thinning>, freed: Option<u64>) {
        if let Some(f) = freed {
            app.set_error(tr("thin-done", &[("size", &ceteris_app::formats::size(f))]).into());
        }
        let Some(plan) = plan.filter(|_| !self.thin_declined) else {
            return;
        };
        let (text, ask) = caches::thinning_text(&plan, ceteris_run::cache::RUN_BUDGET);
        if ask {
            app.set_thin_offer(text.into());
            self.thin_offer = Some(plan);
        } else {
            // Nothing to thin: named once, like the start-up notice.
            app.set_error(text.into());
            self.thin_declined = true;
        }
    }

    /// Shows the newest branch snapshot, if one arrived.
    fn show_branches(&mut self, app: &AppWindow) {
        let Some(snap) = self.branches.latest() else {
            return;
        };
        self.doc.update(&snap);
        if let Some(Err(e)) = self.autosave.as_mut().map(|a| a.record(&self.doc)) {
            app.set_error(tr("autosave-error", &[("error", &e.to_string())]).into());
        }
        remember(self.settings.as_mut(), &self.doc, app);
        app.set_document(document_title(&self.doc).into());
        app.set_read_only(self.doc.read_only.is_some());
        let Snapshot {
            branch,
            cursor,
            rows,
            log,
            hash,
            view,
            error,
            pairing,
            thinning,
            thinned,
            ..
        } = snap;
        self.offer_thinning(app, thinning, thinned);
        app.set_can_difference(pairing.is_some());
        if pairing.is_none() {
            app.set_difference(false);
        }
        let moved = self.pairing != pairing || self.cursor != cursor;
        self.pairing = pairing;
        self.cursor = cursor;
        self.show_comparison(app);
        if moved && self.difference(app).is_some() {
            self.paint(app);
        }
        app.set_branch_rows(model(
            rows.into_iter()
                .map(|r| BranchRow {
                    label: match r.fork_tick {
                        Some(t) => tr(
                            "branch-row-fork",
                            &[("tick", &t.to_string()), ("edits", &r.edits.to_string())],
                        ),
                        None => tr("branch-row-root", &[("edits", &r.edits.to_string())]),
                    }
                    .into(),
                    current: r.id == branch,
                    id: r.id.into(),
                    depth: r.depth as i32,
                })
                .collect(),
        ));
        app.set_branch_log(model(log.into_iter().map(Into::into).collect()));
        app.set_branch_cursor(cursor as i32);
        app.set_branch_name(branch.into());
        app.set_branch_hash(hash.into());
        app.set_branch_error(error.unwrap_or_default().into());
        // A seek, run-to, switch or fork moves the cursor; the map shows the world there and
        // the free-running clock stops, so the two never fight over the map.
        let at = (app.get_branch_name().to_string(), cursor);
        if let Some(view) = view
            && self.followed.as_ref() != Some(&at)
        {
            self.followed = Some(at);
            self.clock.playing = false;
            self.stepping = false;
            self.current = Some(view);
            self.next = None;
            self.paint(app);
            if self.selected.is_some() {
                self.inspect(app);
            }
        }
    }

    /// The fan chart and the paired-difference chart of pack province `p` (W3).
    fn fan_figures(d: &effects::Diff, p: usize, place: &str) -> Vec<Figure> {
        let Some(Some(f)) = d.fans.get(p) else {
            return Vec::new();
        };
        let pairing = &d.request.pairing;
        let date = |t: u32| clock::date(t, 0);
        let words = fan::Words {
            place,
            series: &d.title,
            unit: &d.unit,
            branch: &pairing.branch,
            baseline: &pairing.baseline,
            members: pairing.seeds.len(),
            date: &date,
            number: &modes::fmt,
        };
        let Some(figures) = fan::figures(&f.branch, &f.baseline, &f.difference, &words) else {
            return Vec::new();
        };
        figures
            .into_iter()
            .map(|f| Figure {
                title: f.title.into(),
                subtitle: f.subtitle.into(),
                source: f.source.into(),
                band_a: f.band_a.into(),
                mid_a: f.mid_a.into(),
                label_a: f.label_a.into(),
                label_a_y: f.label_a_y as f32,
                band_b: f.band_b.into(),
                mid_b: f.mid_b.into(),
                label_b: f.label_b.into(),
                label_b_y: f.label_b_y as f32,
                grid: f.grid.into(),
                y_labels: model(
                    f.y_labels
                        .into_iter()
                        .map(|(text, y)| AxisLabel {
                            text: text.into(),
                            y: y as f32,
                        })
                        .collect(),
                ),
                start: f.start.into(),
                end: f.end.into(),
            })
            .collect()
    }

    /// The why panel for the picked province: an offer to explain, the job running, or the
    /// shares it found.
    fn show_why(&self, app: &AppWindow) {
        let request = self.why_request(app).filter(|r| {
            self.diff
                .as_ref()
                .is_some_and(|d| d.request.pairing == r.pairing && d.request.ticks == r.ticks)
        });
        app.set_can_explain(request.is_some());
        let (mut note, mut lines) = (String::new(), Vec::new());
        if let Some(r) = &request {
            if let Some(w) = self.why_result.as_ref().filter(|w| &w.request == r) {
                if w.channels.is_empty() {
                    note = tr("why-still", &[("series", &w.title.to_lowercase())]);
                } else {
                    note = tr(
                        "why-note",
                        &[
                            ("series", &w.title),
                            ("date", &clock::date(r.ticks, 0)),
                            ("total", &effects::signed(w.total)),
                            ("unit", &w.unit),
                            ("members", &r.pairing.seeds.len().to_string()),
                            (
                                "percent",
                                &format!("{:.0}", ceteris_run::effects::BOOTSTRAP_LEVEL * 100.0),
                            ),
                        ],
                    );
                    lines = why::lines(&w.channels)
                        .into_iter()
                        .map(|l| WhyLine {
                            text: l.text.into(),
                            bar: l.bar as f32,
                            uncertain: l.uncertain,
                        })
                        .collect();
                }
            } else if self.why_requested.as_ref() == Some(r) {
                note = tr(
                    "why-running",
                    &[("members", &r.pairing.seeds.len().to_string())],
                );
            }
        }
        app.set_why_note(note.into());
        app.set_why_lines(model(lines));
    }

    /// The comparison request for the current branch at the branch cursor, when the branch
    /// sets one tariff of its own against its parent.
    fn comparison_request(&self) -> Option<comparison::Request> {
        let pairing = self.pairing.clone()?;
        comparison::available(&pairing).then(|| comparison::Request {
            pairing,
            ticks: self.cursor,
            pack: Some(self.build.pack.clone()),
        })
    }

    /// The equilibrium comparison in the branches panel: an offer to compare, the job running,
    /// or each outcome's verdicts. A result stands while the branch and its parent are the
    /// same: the cursor only moves the gap at the last tick, which the panel does not show.
    fn show_comparison(&self, app: &AppWindow) {
        let request = self.comparison_request();
        app.set_can_compare(request.is_some());
        let (mut note, mut lines) = (String::new(), Vec::new());
        if let Some(r) = &request {
            let same = |q: &comparison::Request| q.pairing == r.pairing;
            if let Some(c) = self.comparison_result.as_ref().filter(|c| same(&c.request)) {
                let (n, l) = comparison::panel(&c.rows, r.pairing.seeds.len());
                note = n;
                lines = l
                    .into_iter()
                    .map(|l| ComparisonLine {
                        outcome: l.outcome.into(),
                        graded: l.graded.into(),
                        ten_year: l.ten_year.into(),
                        flagged: l.flagged,
                    })
                    .collect();
            } else if self.comparison_requested.as_ref().is_some_and(same) {
                note = tr(
                    "comparison-running",
                    &[("members", &r.pairing.seeds.len().to_string())],
                );
            }
        }
        app.set_comparison_note(note.into());
        app.set_comparison_lines(model(lines));
    }

    /// Shows the comparison job's newest result.
    fn show_comparison_result(&mut self, app: &AppWindow) {
        match self.comparison.latest() {
            None => {}
            Some(Ok(c)) => {
                self.comparison_result = Some(c);
                self.show_comparison(app);
            }
            Some(Err(e)) => {
                app.set_error(tr("comparison-failed", &[("error", &e)]).into());
                self.comparison_requested = None;
                self.show_comparison(app);
            }
        }
    }

    /// Shows the why job's newest result.
    fn show_why_result(&mut self, app: &AppWindow) {
        match self.why.latest() {
            None => {}
            Some(Ok(w)) => {
                self.why_result = Some(w);
                self.show_why(app);
            }
            Some(Err(e)) => {
                app.set_error(tr("why-failed", &[("error", &e)]).into());
                self.why_requested = None;
                self.show_why(app);
            }
        }
    }

    /// Shows the effects job's newest result when it is for the map on show.
    fn show_difference(&mut self, app: &AppWindow) {
        match self.effects.latest() {
            None => {}
            Some(Ok(d)) => {
                let shown = self.difference(app).is_some_and(|r| r == d.request);
                self.diff = Some(d);
                if shown {
                    self.paint(app);
                    if self.selected.is_some() {
                        self.inspect(app);
                    }
                }
            }
            Some(Err(e)) => {
                app.set_error(tr("diff-failed", &[("error", &e)]).into());
                app.set_difference(false);
                self.requested = None;
                self.paint(app);
            }
        }
    }

    /// Takes the next view from the ring if there is room for it; true if one came.
    fn pull(&mut self, app: &AppWindow) -> bool {
        if self.next.is_some() {
            return false;
        }
        match self.runner.next() {
            Some(Ok(view)) if self.current.is_none() => self.current = Some(view),
            Some(Ok(view)) => self.next = Some(view),
            Some(Err(halt)) => {
                self.clock.playing = false;
                self.show_halt(app, &halt);
                return false;
            }
            None => return false,
        }
        true
    }

    /// Shows the halt panel and writes the repro bundle (ADR 0214); a world that did not load
    /// has no run to reproduce and gets the plain banner.
    fn show_halt(&mut self, app: &AppWindow, halt: &Halt) {
        if halt.kind == "load" {
            app.set_error(halt.detail.clone().into());
            return;
        }
        tracing::error!(tick = halt.tick, kind = %halt.kind, "run halted");
        let folder = match halt::write_current(halt) {
            Ok(dir) => dir,
            Err(e) => {
                tracing::error!("could not write the repro bundle: {e}");
                app.set_error(tr("halt-bundle-failed", &[("error", &e)]).into());
                PathBuf::new()
            }
        };
        app.set_halt_title(
            tr(
                "halt-title",
                &[("tick", &halt.tick.to_string()), ("kind", &halt.kind)],
            )
            .into(),
        );
        app.set_halt_detail(halt.detail.clone().into());
        app.set_halt_folder(folder.display().to_string().into());
        app.set_halt_open(true);
        self.halt = Some((halt::issue_url(halt), folder));
    }

    /// The UI scale setting (ADR 0221): type, spacing and map labels.
    fn set_ui_scale(&mut self, app: &AppWindow, scale: f64) {
        self.ui_scale = scale;
        self.labelled = None;
        app.global::<Tokens>().set_scale(scale as f32);
        app.window().request_redraw();
    }

    fn execute(&mut self, app: &AppWindow, cmd: Command) {
        let c = &mut self.clock;
        match cmd {
            Command::TogglePause => c.playing = !c.playing,
            Command::Run => c.playing = true,
            Command::Pause => c.playing = false,
            Command::Speed(n) => c.set_speed(n),
            Command::Faster => c.set_speed(c.speed + 1),
            Command::Slower => c.set_speed(c.speed.saturating_sub(1)),
            Command::Step => {
                c.playing = false;
                self.stepping = true;
            }
            Command::Pan(x, y) => {
                let v = self.viewport;
                if let Some(cam) = self.camera.as_mut() {
                    cam.pan(-0.1 * v[0] * f64::from(x), -0.1 * v[1] * f64::from(y));
                }
            }
            Command::ZoomIn | Command::ZoomOut => {
                let v = self.viewport;
                let factor = if cmd == Command::ZoomIn {
                    2f64.sqrt()
                } else {
                    0.5f64.sqrt()
                };
                if let Some(cam) = self.camera.as_mut() {
                    cam.zoom_at(v, [v[0] / 2.0, v[1] / 2.0], factor);
                }
            }
            Command::ToggleBranches => app.set_branches_open(!app.get_branches_open()),
            Command::TogglePedia => {
                if app.get_pedia_open() {
                    app.set_pedia_open(false);
                } else {
                    let hovered = app.global::<Pedia>().get_hovered();
                    let id = pedia::term(&hovered).map(|p| p.id);
                    show_pedia(app, id);
                }
            }
            Command::ZoomReset => {
                let v = self.viewport;
                if let Some(cam) = self.camera.as_mut() {
                    *cam = Camera::fit(v[0], v[1]);
                }
            }
            // Run by `file_command`, outside the state borrow.
            Command::FileNew
            | Command::FileOpen
            | Command::FileSave
            | Command::FileSaveAs
            | Command::FileResimulate => return,
        }
        self.place_labels();
        // Keep the frame clock from counting the paused time.
        self.last_frame = None;
        app.window().request_redraw();
    }
}

fn mode(app: &AppWindow) -> Mode {
    let good = usize::try_from(app.get_good()).unwrap_or(0);
    match app.get_mode() {
        1 => Mode::Terrain,
        // Group 0 is all groups.
        2 => Mode::Resources(usize::try_from(app.get_resource_group() - 1).ok()),
        3 => Mode::Cost,
        4 => Mode::Price(good),
        5 => Mode::Output(good),
        6 => Mode::NetExports(good),
        7 => Mode::Wage,
        8 => Mode::Unemployment,
        _ => Mode::Political,
    }
}

/// Shows the first-run screen over the workspace root's pack sources and cache (the repository,
/// or a download's per-user folder), also when the pack on disk has another format (a rebuild
/// from the cache). `CETERIS_SETUP` shows it over a built pack; `CETERIS_SETUP=fixture` shows the
/// fixture rows instead.
fn run_setup() -> Result<(), Box<dyn std::error::Error>> {
    let win = SetupWindow::new()?;
    install_strings(&win.global::<Strings>(), &locale()?);
    let root = ceteris_pack::sources::workspace_root();
    let first = if std::env::var_os("CETERIS_SETUP").is_some_and(|v| v == "fixture") {
        setup::fixture()
    } else {
        setup::Setup::load(&root, pack_format(&pack_dir()))?
    };
    let state = Rc::new(RefCell::new(first));
    let paint = {
        let (state, weak) = (state.clone(), win.as_weak());
        move || {
            let (s, Some(win)) = (state.borrow(), weak.upgrade()) else {
                return;
            };
            show_setup(&win, &s);
        }
    };
    paint();
    let (s, p, weak) = (state.clone(), paint.clone(), win.as_weak());
    win.on_accept_file(move |path| {
        let file = std::path::Path::new(path.trim());
        // The bytes are read once, into a private copy, and that copy is what is checked and
        // then placed in the cache; the picked file is not opened again.
        let result = (|| {
            use ceteris_pack::fetch;
            let cache = fetch::workspace_cache(&root)?;
            std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
            let limit = s.borrow().manual_limit();
            let (copy, hash, bytes) = setup::import_copy(file, &cache, limit)?;
            let mut next = s.borrow().clone();
            let placed = next
                .accept(&hash, bytes)
                .and_then(|name| fetch::copy_into_cache(&name, &copy, &cache, &hash, bytes));
            let _ = std::fs::remove_file(&copy);
            placed?;
            *s.borrow_mut() = next;
            Ok::<(), String>(())
        })();
        let message = result.err().unwrap_or_default();
        weak.upgrade().inspect(|w| w.set_message(message.into()));
        p();
    });
    win.on_open_page(|url| {
        let _ = halt::open(&url);
    });
    win.run()?;
    Ok(())
}

/// At start: offers to delete the branch caches of other builds the user has not kept, and
/// names this build's cache when it is over the run budget (ADR 0212, #796).
fn offer_caches(app: &AppWindow, st: &mut State) {
    use ceteris_run::cache;
    let root = cache::default_root();
    let kept = match st.settings.as_ref().map(Settings::kept_caches) {
        Some(Ok(k)) => k,
        Some(Err(e)) => {
            app.set_error(e.into());
            return;
        }
        None => Vec::new(),
    };
    match caches::offer(&root, &st.build.engine, &kept) {
        Ok(Some(o)) => {
            app.set_cache_offer(o.text.clone().into());
            st.cache_offer = Some(o);
        }
        Ok(None) => {}
        Err(e) => app.set_error(e.into()),
    }
    let own = cache::list(&root)
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.engine == st.build.engine);
    if let Some(c) = own.filter(|c| c.bytes > cache::RUN_BUDGET) {
        let notice = tr(
            "caches-over-budget",
            &[
                ("size", &ceteris_app::formats::size(c.bytes)),
                ("budget", &ceteris_app::formats::size(cache::RUN_BUDGET)),
            ],
        );
        app.set_error(notice.into());
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "profile")]
    tracy_client::Client::start();
    let pack = pack_dir();
    let logs = ceteris_app::log::root();
    // A log that cannot open leaves the app usable; the bundle then has an empty tail.
    if let Err(e) = ceteris_app::log::init(&logs) {
        eprintln!("log: {e}");
    }
    tracing::info!("Ceteris {} starting", ceteris_run::engine_id());
    let scenario = std::env::var_os("CETERIS_SCENARIO").map(PathBuf::from);
    halt::install(halt::Context::new(&pack, scenario, logs));
    if std::env::var_os("CETERIS_SETUP").is_some()
        || !pack.join("web/provinces.fill").exists()
        || pack_format(&pack).as_deref() != Some(ceteris_geo::pack::PACK_FORMAT)
    {
        return run_setup();
    }
    let dir = pack.join("web");
    let fill = Arc::new(Fill::read(&dir.join("provinces.fill"))?);
    let provinces = Provinces::read(&dir.join("provinces.json"))?;
    // One feature per province: the label and map passes size their buffers by both.
    if fill.features as usize != provinces.len() || provinces.country.len() != provinces.len() {
        return Err(tr(
            "provinces-mismatch",
            &[
                ("folder", &dir.display().to_string()),
                ("features", &fill.features.to_string()),
                ("provinces", &provinces.len().to_string()),
                ("countries", &provinces.country.len().to_string()),
            ],
        )
        .into());
    }
    // Counties are optional: a pack built without them still opens.
    let county_fill = Fill::read(&dir.join("counties.fill"));
    let counties = Counties::read(&dir.join("counties.json"));
    let county_error = match (&county_fill, &counties) {
        (Ok(_), Ok(_)) => None,
        (Err(e), _) | (_, Err(e)) => Some(tr("counties-missing", &[("error", e)])),
    };
    // Disputed areas (ADR 0222) likewise: a pack built before them opens without the layer.
    let disputed = Fill::read(&dir.join("disputed.fill"))
        .and_then(|f| Ok((f, Disputed::read(&dir.join("disputed.json"))?)));
    let pack_error = match (county_error, &disputed) {
        (e, Ok(_)) => e,
        (e, Err(d)) => Some(
            e.into_iter()
                .chain([tr("disputed-missing", &[("error", d)])])
                .collect::<Vec<_>>()
                .join("; "),
        ),
    };
    let (disputed_fill, disputed) = disputed.ok().unzip();
    let county_fill = county_fill.ok().map(Arc::new);
    // Both run while the window and the GPU device start.
    let chunking = {
        let (p, c) = (fill.clone(), county_fill.clone());
        std::thread::spawn(move || (Chunks::new(&p), c.as_deref().map(Chunks::new)))
    };
    let anchoring = {
        let (f, p) = (fill.clone(), provinces.clone());
        std::thread::spawn(move || Anchors::new(&f, &p))
    };
    let bench = std::env::var_os("CETERIS_BENCH").map(|_| Bench::new());

    // Timestamp queries time the map passes for the benchmark and Tracy.
    let wgpu_config = if bench.is_some() || cfg!(feature = "profile") {
        let mut settings = slint::wgpu_30::WGPUSettings::default();
        settings.device_required_features = slint::wgpu_30::wgpu::Features::TIMESTAMP_QUERY;
        slint::wgpu_30::WGPUConfiguration::Automatic(settings)
    } else {
        slint::wgpu_30::WGPUConfiguration::default()
    };
    slint::BackendSelector::new()
        .require_wgpu_30(wgpu_config)
        .select()?;
    let app = AppWindow::new()?;
    install_strings(&app.global::<Strings>(), &locale()?);
    app.set_version(ceteris_run::engine_id().into());
    app.set_licence(env!("CARGO_PKG_LICENSE").into());
    let (credits, note) = pack_credits(&pack);
    app.set_credits(model(
        credits
            .into_iter()
            .map(|c| CreditRow {
                name: c.name.into(),
                provider: c.provider.into(),
                licence: c.licence.into(),
                attribution: c.attribution.into(),
            })
            .collect(),
    ));
    app.set_credits_note(note.into());
    if let Some(e) = pack_error {
        app.set_error(e.into());
    }
    let freight = Freight::spawn(pack.clone(), provinces.id.clone(), waker(&app));
    // The economy both background jobs run, loaded once by whichever asks first.
    let load = {
        let pack = pack.clone();
        let econ: Arc<OnceLock<Result<Arc<EconInputs>, String>>> = Arc::default();
        move || econ.get_or_init(|| inputs(&pack)).clone()
    };
    let effects = Job::spawn(load.clone(), effects::run, waker(&app));
    let why = Job::spawn(load.clone(), why::run, waker(&app));
    let comparison = Job::spawn(load, comparison::run, waker(&app));
    let runner = Runner::spawn(
        4,
        {
            let pack = pack.clone();
            move || econ(&pack)
        },
        {
            let layout = OnceLock::new();
            move |sim| {
                let layout = layout.get_or_init(|| Arc::new(econ::Layout::new(sim.world())));
                View::new(sim, layout)
            }
        },
        waker(&app),
    );
    let year = ceteris_pack::manifest::year(&pack)?;
    let build = Build {
        engine: ceteris_run::engine_id(),
        pack_hash: ceteris_pack::manifest::pack_hash(&pack)?,
        year: u32::try_from(year).map_err(|_| {
            tr(
                "pack-year-out-of-range",
                &[
                    ("pack", &pack.display().to_string()),
                    ("year", &year.to_string()),
                ],
            )
        })?,
        pack: pack.clone(),
    };
    let autosave = match Autosave::default_dir().map(|d| Autosave::open(&d)) {
        Some(Ok(a)) => Some(a),
        Some(Err(e)) => {
            app.set_error(tr("autosave-off", &[("error", &e.to_string())]).into());
            None
        }
        None => None,
    };
    let settings = match Settings::default_path().map(|p| Settings::load(&p)) {
        Some(Ok(s)) => Some(s),
        Some(Err(e)) => {
            app.set_error(tr("settings-off", &[("error", &e.to_string())]).into());
            None
        }
        None => None,
    };
    let first = first_document(&app, autosave.as_ref(), settings.as_ref());
    let branches = Host::spawn(
        first,
        {
            let build = build.clone();
            let economy = OnceLock::new();
            move |s| branch_session(&build, &economy, s)
        },
        {
            let layout = OnceLock::new();
            move |sim| {
                let layout = layout.get_or_init(|| Arc::new(econ::Layout::new(sim.world())));
                View::new(sim, layout)
            }
        },
        waker(&app),
    );
    let labels = Rc::new(VecModel::default());
    app.set_labels(labels.clone().into());
    let state = Rc::new(RefCell::new(State {
        anchors: None,
        anchoring: Some(anchoring),
        labels,
        labelled: None,
        fills: Some((fill, county_fill, disputed_fill, chunking)),
        provinces,
        counties: counties.ok(),
        disputed,
        // The benchmark recolours counties, so it shows them, unless asked for the default
        // view (`CETERIS_BENCH=default`).
        style: Style {
            county_fill: bench.is_some()
                && std::env::var_os("CETERIS_BENCH").is_none_or(|v| v != "default"),
            ..Style::default()
        },
        map: None,
        camera: None,
        viewport: [1.0, 1.0],
        scale_factor: 1.0,
        ui_scale: 1.0,
        pick: None,
        picking: None,
        mode: Mode::Political,
        fill: None,
        next_fill: None,
        selected: None,
        freight,
        costs: None,
        bench,
        runner,
        branches,
        doc: Document::default(),
        autosave,
        settings,
        cache_offer: None,
        thin_offer: None,
        thin_declined: false,
        build,
        halt: None,
        clock: Clock::default(),
        current: None,
        next: None,
        stepping: false,
        last_frame: None,
        followed: None,
        pairing: None,
        cursor: 0,
        effects,
        requested: None,
        diff: None,
        why,
        why_requested: None,
        why_result: None,
        comparison,
        comparison_requested: None,
        comparison_result: None,
    }));
    let saved_scale = state.borrow().settings.as_ref().map(Settings::ui_scale);
    match saved_scale {
        Some(Ok(Some(scale))) => state.borrow_mut().set_ui_scale(&app, scale),
        Some(Err(e)) => app.set_error(e.into()),
        _ => {}
    }
    let (flags, errors) = a11y::Flags::resolve(a11y::from_os(), state.borrow().settings.as_ref());
    let tokens = app.global::<Tokens>();
    tokens.set_high_contrast(flags.high_contrast);
    tokens.set_reduced_motion(flags.reduced_motion);
    tokens.set_reduced_transparency(flags.reduced_transparency);
    if !errors.is_empty() {
        app.set_error(errors.join("; ").into());
    }
    offer_caches(&app, &mut state.borrow_mut());
    state.borrow_mut().paint(&app);

    let s = state.clone();
    let weak = app.as_weak();
    app.on_pan(move |dx, dy| {
        let mut s = s.borrow_mut();
        let [dx, dy] = s.physical(dx, dy);
        if let Some(c) = s.camera.as_mut() {
            c.pan(dx, dy);
        }
        s.place_labels();
        weak.upgrade().inspect(|a| a.window().request_redraw());
    });
    let s = state.clone();
    let weak = app.as_weak();
    app.on_zoom(move |x, y, delta| {
        let mut s = s.borrow_mut();
        let (px, viewport) = (s.physical(x, y), s.viewport);
        if let Some(c) = s.camera.as_mut() {
            c.zoom_at(viewport, px, libm::exp2(f64::from(delta) / 240.0));
        }
        s.place_labels();
        weak.upgrade().inspect(|a| a.window().request_redraw());
    });
    for click in [true, false] {
        let s = state.clone();
        let weak = app.as_weak();
        let handler = move |x, y| {
            let mut s = s.borrow_mut();
            let at = s.physical(x, y);
            s.request_pick(at, click);
            weak.upgrade().inspect(|a| a.window().request_redraw());
        };
        if click {
            app.on_select(handler);
        } else {
            app.on_hover(handler);
        }
    }
    let s = state.clone();
    let weak = app.as_weak();
    app.on_unhover(move || {
        let Some(app) = weak.upgrade() else { return };
        s.borrow_mut().style.hover = None;
        app.set_status("".into());
        app.window().request_redraw();
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_explain(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        if let Some(r) = s.why_request(&app) {
            s.why.send(r.clone());
            s.why_requested = Some(r);
            s.show_why(&app);
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_compare(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        if let Some(r) = s.comparison_request() {
            s.comparison.send(r.clone());
            s.comparison_requested = Some(r);
            s.show_comparison(&app);
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_close_inspector(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        s.selected = None;
        s.style.selected = None;
        s.inspect(&app);
        app.window().request_redraw();
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_mode_changed(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        s.mode = mode(&app);
        if s.mode == Mode::Cost
            && s.costs.is_none()
            && let Some((p, _, _)) = s.selected
        {
            s.freight.request(p);
        }
        s.paint(&app);
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_counties(move |on| {
        s.borrow_mut().style.county_borders = on;
        weak.upgrade().inspect(|a| a.window().request_redraw());
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_ui_scale(move |scale| {
        let Some(app) = weak.upgrade() else { return };
        let mut s = s.borrow_mut();
        s.set_ui_scale(&app, f64::from(scale));
        if let Some(Err(e)) = s
            .settings
            .as_mut()
            .map(|t| t.set_ui_scale(f64::from(scale)))
        {
            app.set_error(tr("settings-error", &[("error", &e.to_string())]).into());
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_accessibility(move |i, on| {
        let Some(app) = weak.upgrade() else { return };
        let key = a11y::KEYS[i as usize];
        app.window().request_redraw();
        if let Some(Err(e)) = s
            .borrow_mut()
            .settings
            .as_mut()
            .map(|t| t.set_flag(key, on))
        {
            app.set_error(tr("settings-error", &[("error", &e.to_string())]).into());
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_command(move |name| {
        let Some(app) = weak.upgrade() else { return };
        match commands::by_name(&name) {
            Some(cmd) if cmd.is_file() => file_command(&s, &app, cmd),
            Some(cmd) => s.borrow_mut().execute(&app, cmd),
            None => {}
        }
    });

    let s = state.clone();
    app.on_branch_command(move |line| s.borrow().branches.send(&line));

    let s = state.clone();
    let weak = app.as_weak();
    app.on_key(move |text, ctrl, alt, shift| {
        let Some(app) = weak.upgrade() else {
            return false;
        };
        let chord = commands::chord(&key_name(&text), ctrl, alt, shift);
        let Some(cmd) = commands::lookup(&chord) else {
            return false;
        };
        if cmd.is_file() {
            // Dialogs run their own event loop: the state is not borrowed across them.
            let (s, app) = (s.clone(), app.as_weak());
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                app.upgrade().inspect(|a| file_command(&s, a, cmd));
            });
        } else {
            s.borrow_mut().execute(&app, cmd);
        }
        true
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.window().on_close_requested(move || {
        let Some(app) = weak.upgrade() else {
            return slint::CloseRequestResponse::HideWindow;
        };
        if !settle(&s, &app) {
            return slint::CloseRequestResponse::KeepWindowShown;
        }
        if let Some(Err(e)) = s.borrow_mut().autosave.as_mut().map(Autosave::close) {
            eprintln!("autosave: {e}");
        }
        slint::CloseRequestResponse::HideWindow
    });

    app.global::<Pedia>()
        .on_tip(|term| pedia::tip(&term).into());
    let weak = app.as_weak();
    app.on_pedia_page(move |id| {
        weak.upgrade().inspect(|a| show_pedia(a, Some(&id)));
    });

    let weak = app.as_weak();
    app.on_dismiss_error(move || {
        weak.upgrade().inspect(|a| a.set_error("".into()));
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_delete_caches(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        if let Some(offer) = st.cache_offer.take() {
            let (freed, failure) = caches::delete(&offer, &st.build.engine);
            app.set_cache_offer("".into());
            match failure {
                Some(e) => app.set_error(e.into()),
                None => app.set_error(
                    tr(
                        "caches-deleted",
                        &[("size", &ceteris_app::formats::size(freed))],
                    )
                    .into(),
                ),
            }
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_keep_caches(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        app.set_cache_offer("".into());
        let Some(offer) = st.cache_offer.take() else {
            return;
        };
        let engines: Vec<String> = offer.caches.into_iter().map(|c| c.engine).collect();
        if let Some(Err(e)) = st.settings.as_mut().map(|t| t.keep_caches(&engines)) {
            app.set_error(e.into());
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_thin(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        app.set_thin_offer("".into());
        if let Some(plan) = st.thin_offer.take() {
            st.branches.thin(plan);
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_keep_snapshots(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut st = s.borrow_mut();
        app.set_thin_offer("".into());
        st.thin_offer = None;
        st.thin_declined = true;
    });

    let weak = app.as_weak();
    app.on_dismiss_halt(move || {
        weak.upgrade().inspect(|a| a.set_halt_open(false));
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_open_bundle(move || {
        let Some((_, dir)) = s.borrow().halt.clone() else {
            return;
        };
        if let Err(e) = halt::open(&dir.display().to_string()) {
            weak.upgrade().inspect(|a| a.set_error(e.into()));
        }
    });

    let s = state.clone();
    let weak = app.as_weak();
    app.on_report_problem(move || {
        let Some((url, dir)) = s.borrow().halt.clone() else {
            return;
        };
        // The bundle is not uploaded: the folder opens beside the form to attach it from.
        let opened = halt::open(&url).and_then(|()| halt::open(&dir.display().to_string()));
        if let Err(e) = opened {
            weak.upgrade().inspect(|a| a.set_error(e.into()));
        }
    });

    let weak = app.as_weak();
    app.window().set_rendering_notifier(move |rendering, api| {
        let slint::GraphicsAPI::WGPU30 { device, queue, .. } = api else {
            return;
        };
        let Some(app) = weak.upgrade() else { return };
        let mut s = state.borrow_mut();
        match rendering {
            slint::RenderingState::RenderingSetup => {
                let (fill, counties, disputed, chunking) = s.fills.take().expect("setup runs once");
                let (chunks, county_chunks) = chunking.join().expect("chunking does not panic");
                s.map = Some(Map::with_chunks(
                    device,
                    queue,
                    (&fill, chunks),
                    counties.as_deref().zip(county_chunks),
                    disputed.as_ref().map(|d| (d, Chunks::new(d))),
                    &s.provinces.country,
                ));
            }
            slint::RenderingState::BeforeRendering => {
                zone!("before rendering");
                s.present(&app);
                if s.anchoring.as_ref().is_some_and(JoinHandle::is_finished) {
                    let anchors = s.anchoring.take().map(JoinHandle::join);
                    s.anchors = anchors.and_then(Result::ok);
                }
                if s.anchoring.is_some() {
                    app.window().request_redraw();
                }
                match s.freight.poll() {
                    Some(Ok(costs)) => {
                        s.costs = Some(costs);
                        s.paint(&app);
                        s.inspect(&app);
                    }
                    Some(Err(e)) => app.set_error(e.into()),
                    None => {}
                }
                s.scale_factor = f64::from(app.window().scale_factor());
                let viewport = s.physical(app.get_map_width(), app.get_map_height());
                s.viewport = viewport.map(|v| v.round().max(1.0));
                let viewport = s.viewport;
                let mut camera = *s
                    .camera
                    .get_or_insert_with(|| Camera::fit(viewport[0], viewport[1]));
                // The benchmark moves the real camera, so its frames include label placement.
                if let State {
                    bench: Some(b),
                    map: Some(m),
                    ..
                } = &mut *s
                {
                    camera = b.frame(m, queue, viewport, camera);
                    s.camera = Some(camera);
                }
                // Placed here only when the camera did not move through a callback: the first
                // frame, a resize, a UI scale change, anchors arriving. Text changes made while
                // rendering show on the next frame.
                if s.place_labels() {
                    app.window().request_redraw();
                }
                let State {
                    map,
                    bench,
                    style,
                    fill,
                    next_fill,
                    pick,
                    picking,
                    ..
                } = &mut *s;
                let Some(map) = map.as_mut() else { return };
                if let Some(fill) = fill.take() {
                    map.set_colours(queue, Layer::Provinces, &fill);
                }
                if let Some(fill) = next_fill.take() {
                    map.set_next_colours(queue, &fill);
                }
                let pick = if map.pick_pending() {
                    None
                } else {
                    pick.take().map(|(at, click)| {
                        *picking = Some(click);
                        at
                    })
                };
                if let Some(texture) = map.render(
                    device,
                    queue,
                    viewport.map(|v| v as u32),
                    &camera,
                    *style,
                    pick,
                ) {
                    match slint::Image::try_from(texture) {
                        Ok(image) => app.set_map_texture(image),
                        Err(e) => eprintln!("map texture: {e}"),
                    }
                }
                if let (Some(b), Some(t)) = (bench.as_mut(), map.gpu_times()) {
                    b.gpu(t);
                }
                if let Some(picked) = map.poll_pick(device) {
                    let click = s.picking.take().unwrap_or(false);
                    s.picked(&app, picked, click);
                    app.window().request_redraw();
                } else if s.pick.is_some() || s.map.as_ref().is_some_and(Map::pick_pending) {
                    app.window().request_redraw();
                }
            }
            slint::RenderingState::AfterRendering => {
                #[cfg(feature = "profile")]
                tracy_client::frame_mark();
                if let Some(b) = s.bench.take_if(|b| b.done()) {
                    b.report();
                    let _ = slint::quit_event_loop();
                } else if s.bench.is_some() {
                    app.window().request_redraw();
                }
            }
            _ => {}
        }
    })?;
    app.run()?;
    Ok(())
}

/// Paints the setup window from its model: disk line, rebuild notice and one row per source.
fn show_setup(win: &SetupWindow, s: &setup::Setup) {
    win.set_disk(s.disk_line().into());
    win.set_disk_ok(s.disk_ok());
    win.set_notice(s.rebuild_notice().unwrap_or_default().into());
    win.set_can_build(s.can_build());
    win.set_rows(model(
        s.sources
            .iter()
            .map(|r| SetupRow {
                name: r.name.clone().into(),
                licence: r.licence.clone().into(),
                size: ceteris_app::formats::size(r.bytes).into(),
                status: r.status().into(),
                manual_page: r.manual.as_ref().map_or("", |m| &m.page).into(),
                ready: r.state == setup::State::Verified,
                optional: r.optional,
            })
            .collect(),
    ));
}

fn describe(
    provinces: &Provinces,
    counties: Option<&Counties>,
    disputed: Option<&Disputed>,
    picked: Picked,
) -> String {
    let Some(p) = picked.province.map(|p| p as usize) else {
        return String::new();
    };
    let country = &provinces.countries.name[provinces.country[p] as usize];
    let place = format!("{} ({}), {country}", provinces.name[p], provinces.id[p]);
    let place = match (picked.county, counties) {
        (Some(c), Some(counties)) => format!("{}, {place}", counties.name[c as usize]),
        _ => place,
    };
    match (picked.disputed, disputed) {
        (Some(k), Some(d)) => tr(
            "describe-disputed",
            &[("place", &place), ("name", &d.name[k as usize])],
        ),
        _ => place,
    }
}

#[cfg(test)]
mod ui_tests;
