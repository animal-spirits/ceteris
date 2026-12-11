//! The ADR 0221 tests on the real UI (RFC 0397): every panel open at 200% in the default
//! window clips no text, and every control a pointer can use has an accessible label. Runs on
//! Slint's testing backend, which lays text out with the bundled fonts.

use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_tree::{ItemRc, ParentItemTraversalMode};
use i_slint_core::items::{
    AccessibleRole, ComplexText, Flickable, SimpleText, StyledTextItem, TouchArea,
};
use i_slint_core::layout::Orientation;
use i_slint_core::lengths::LogicalPoint;
use i_slint_core::window::WindowInner;
use slint::{ComponentHandle, LogicalSize, ModelRc, SharedString, VecModel};

use super::*;

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

fn s(text: &str) -> SharedString {
    text.into()
}

fn bundle(locale: &str) -> std::rc::Rc<ceteris_app::strings::Bundle> {
    std::rc::Rc::new(ceteris_app::strings::Bundle::new(locale).unwrap())
}

/// The main window in `locale` with every panel open and plausible, long content.
/// Text the app builds in Rust comes from `rust.ftl` in `locale`, as in the running app.
fn every_panel(locale: &str) -> AppWindow {
    ceteris_app::strings::set_locale(locale).unwrap();
    let app = AppWindow::new().unwrap();
    install_strings(&app.global::<Strings>(), &bundle(locale));
    app.set_document(s("Tariff war 2018, high pass-through.toml*"));
    app.set_status(tr("economy-loading", &[]).into());
    app.set_legend_title(s("GDP per capita, PPP"));
    app.set_legend(model(vec![
        LegendItem {
            colour: slint::Color::from_rgb_u8(0x5E, 0x45, 0xA3),
            label: tr(
                "legend-side",
                &[
                    ("side", &tr("legend-out", &[])),
                    ("range", &tr("range-plus", &[("low", "40,000")])),
                    ("unit", &tr("unit-per-labour-unit", &[])),
                ],
            )
            .into(),
        };
        5
    ]));
    app.set_legend_note(tr("diff-note", &[("percent", "90")]).into());
    app.set_inspector_open(true);
    app.set_inspector_title(s("Guangdong, China"));
    app.set_inspector(model(vec![
        Row {
            key: tr("inspect-county-elevation", &[]).into(),
            value: s("126,012,510"),
            number: true,
            heading: false,
        },
        Row {
            key: tr(
                "inspect-economy",
                &[("tick", "214"), ("date", "14 March 2018")],
            )
            .into(),
            value: s(""),
            number: false,
            heading: true,
        },
        Row {
            key: tr("inspect-disputed-held", &[]).into(),
            value: s("1.0423"),
            number: true,
            heading: false,
        },
    ]));
    let figure = Figure {
        title: s("Real GDP, this branch and its parent"),
        subtitle: s("index, 2000 = 100, 90% band over 32 seeds"),
        source: s("Ceteris ensemble, run 3f2a9c, pack 2026.11"),
        label_a: s("Tariff war"),
        label_b: s("Baseline"),
        label_a_y: 0.3,
        label_b_y: 0.6,
        y_labels: model(vec![
            AxisLabel {
                text: s("120"),
                y: 0.1,
            },
            AxisLabel {
                text: s("100"),
                y: 0.9,
            },
        ]),
        start: s("2000"),
        end: s("2030"),
        ..Figure::default()
    };
    app.set_inspector_figures(model(vec![figure; 2]));
    app.set_can_explain(true);
    app.set_why_note(
        tr(
            "why-note",
            &[
                ("series", "Real GDP"),
                ("date", "14 March 2018"),
                ("total", "-1.8"),
                ("unit", "%"),
                ("members", "32"),
                ("percent", "90"),
            ],
        )
        .into(),
    );
    let why = |channel: &str, share, low, high| {
        tr(
            "why-line",
            &[
                ("channel", &tr(channel, &[])),
                ("share", share),
                ("low", low),
                ("high", high),
            ],
        )
        .into()
    };
    app.set_why_lines(model(vec![
        WhyLine {
            text: why("why-prices", "35%", "28%", "41%"),
            bar: 0.35,
            uncertain: false,
        },
        WhyLine {
            text: why("why-trade-shares", "-4%", "-9%", "2%"),
            bar: -0.04,
            uncertain: true,
        },
    ]));
    app.set_error(
        tr(
            "settings-off",
            &[(
                "error",
                "/home/user/.config/ceteris/settings.toml: permission denied",
            )],
        )
        .into(),
    );
    app.set_halt_open(true);
    app.set_halt_title(
        tr(
            "halt-title",
            &[("tick", "214"), ("kind", "market did not clear")],
        )
        .into(),
    );
    app.set_halt_detail(s(
        "Good 7 at node 112 kept an excess demand of 3.2e-4 after 200 steps.",
    ));
    app.set_halt_folder(s(
        "/home/user/.local/share/ceteris/halts/2026-11-30T21-40-12",
    ));
    app.set_about_open(true);
    app.set_version(s("0.9.0 (3f2a9c1, 2026-11-30)"));
    app.set_licence(s("AGPL-3.0-or-later"));
    app.set_credits_open(true);
    app.set_credits(model(vec![
        CreditRow {
            name: s("Admin 1 states and provinces"),
            provider: s("Natural Earth (NACIS)"),
            licence: s("Public domain"),
            attribution: s("Made with Natural Earth"),
        };
        3
    ]));
    app.set_credits_note(tr("credits-no-manifest", &[]).into());
    app.set_branches_open(true);
    app.set_branch_rows(model(vec![
        BranchRow {
            id: s("b0"),
            label: s("Baseline"),
            depth: 0,
            current: false,
        },
        BranchRow {
            id: s("b1"),
            label: s("Tariff war from 2018-03, high pass-through"),
            depth: 1,
            current: true,
        },
    ]));
    app.set_branch_log(model(vec![s("2018-03 tariff 25% on steel, United States")]));
    app.set_branch_name(s("Tariff war"));
    app.set_branch_hash(s("run 3f2a9c1d"));
    app.set_branch_error(tr("diff-failed", &[("error", "no branch named b9")]).into());
    app.set_can_compare(true);
    let (note, lines) = ceteris_app::comparison::panel(&planted_comparison(), 8);
    app.set_comparison_note(note.into());
    app.set_comparison_lines(model(
        lines
            .into_iter()
            .map(|l| ComparisonLine {
                outcome: l.outcome.into(),
                graded: l.graded.into(),
                ten_year: l.ten_year.into(),
                flagged: l.flagged,
            })
            .collect(),
    ));
    app.set_pedia_open(true);
    app.set_pedia_title(s("Price formation"));
    app.set_pedia_body(s(
        "Each node clears every good by a tatonnement over the tick.",
    ));
    app.set_pedia_source(
        tr(
            "pedia-source",
            &[("file", "docs/pedia/terms.toml"), ("commit", "3f2a9c1")],
        )
        .into(),
    );
    app.set_pedia_links(model(vec![PediaLink {
        label: s("Trade nodes"),
        page: s("trade-nodes"),
    }]));
    app.set_can_difference(true);
    app.set_running(true);
    app.set_date(s("14 March 2018"));
    app.set_tick(214);
    app.set_sim_bound(true);
    app
}

/// The comparison's rows from planted readings (#1147): exporter output is flagged at the
/// graded horizon, the flow agrees there and is still adjusting at the ten-year mark, the rest
/// agree throughout.
fn planted_comparison() -> Vec<ceteris_calibrate::comparison::Row> {
    use ceteris_calibrate::comparison::{Graded, Reading, rows};
    use ceteris_run::effects::Interval;
    let reading = |mean: f64, reference: f64| Reading {
        simulated: Interval {
            mean,
            lo: mean * 0.9,
            hi: mean * 1.1,
        },
        reference,
    };
    let at = |flow: f64, exporter: f64| {
        vec![
            reading(1.0, 1.0),
            reading(1.0, exporter),
            reading(1.0, flow),
            reading(-1.0, -1.0),
            reading(0.5, 0.5),
        ]
    };
    let graded = Graded {
        reads: vec![(64, at(3.0, 1.0)), (124, at(3.0, 1.0)), (184, at(1.0, 3.0))],
        settled: true,
    };
    rows((8, &at(1.0, 1.0)), (28, &at(1.0, 1.0)), &graded)
}

fn init() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    static INIT: std::sync::Once = std::sync::Once::new();
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    INIT.call_once(i_slint_backend_testing::init_no_event_loop);
    guard
}

/// Every visible item of the window, popups aside.
fn items(window: &slint::Window) -> Vec<ItemRc> {
    let root = ItemRc::new_root(WindowInner::from_pub(window).component());
    let mut out = vec![root.clone()];
    root.visit_descendants(|item| {
        if item.is_visible() {
            out.push(item.clone());
        }
        std::ops::ControlFlow::<()>::Continue(())
    });
    out
}

/// An item's element names, for messages.
fn name(item: &ItemRc) -> String {
    let names = item
        .element_type_names_and_ids(0)
        .unwrap_or_default()
        .into_iter()
        .map(|(ty, id)| {
            if id.is_empty() {
                ty.to_string()
            } else {
                format!("{ty} {id}")
            }
        })
        .collect::<Vec<_>>();
    let text = item
        .downcast::<SimpleText>()
        .map(|t| t.as_pin_ref().text())
        .or_else(|| {
            item.downcast::<ComplexText>()
                .map(|t| t.as_pin_ref().text())
        })
        .unwrap_or_default();
    format!("{} {text:?}", names.join(" < "))
}

fn scrolls(item: &ItemRc) -> bool {
    ancestry(item)
        .skip(1)
        .any(|i| i.downcast::<Flickable>().is_some())
}

/// Text items narrower or shorter than their own minimum (the layout squeezed them), or, outside
/// a scrolling area, reaching past the window.
fn clipped(window: &slint::Window) -> Vec<String> {
    let adapter = WindowInner::from_pub(window).window_adapter();
    let size = window.size().to_logical(window.scale_factor());
    items(window)
        .into_iter()
        .filter(|i| {
            i.downcast::<SimpleText>().is_some()
                || i.downcast::<ComplexText>().is_some()
                || i.downcast::<StyledTextItem>().is_some()
        })
        .filter_map(|i| {
            let g = i.geometry();
            let item = i.borrow();
            let w = item
                .as_ref()
                .layout_info(Orientation::Horizontal, -1.0, &adapter, &i);
            let h = item
                .as_ref()
                .layout_info(Orientation::Vertical, g.width(), &adapter, &i);
            let at = i.map_to_window(LogicalPoint::default());
            let outside = !scrolls(&i)
                && (at.x < -0.5
                    || at.y < -0.5
                    || at.x + g.width() > size.width + 0.5
                    || at.y + g.height() > size.height + 0.5);
            (g.width() + 0.5 < w.min || g.height() + 0.5 < h.min || outside).then(|| {
                format!(
                    "{}: {:.0} x {:.0} at {:.0}, {:.0}, needs {:.0} x {:.0}",
                    name(&i),
                    g.width(),
                    g.height(),
                    at.x,
                    at.y,
                    w.min,
                    h.min
                )
            })
        })
        .collect()
}

/// Slint's own widgets, whose labels the toolkit owns: the in-window menu bar (macOS draws a
/// native one), scroll bars and the AboutSlint badge.
const TOOLKIT: [&str; 4] = [
    "MenuBarItemBase",
    "ScrollBar",
    "ScrollViewButton",
    "AboutSlint",
];

fn ancestry(item: &ItemRc) -> impl Iterator<Item = ItemRc> {
    std::iter::successors(Some(item.clone()), |i| {
        i.parent_item(ParentItemTraversalMode::StopAtPopups)
    })
}

fn in_toolkit(item: &ItemRc) -> bool {
    ancestry(item).any(|i| {
        (0..i.element_count().unwrap_or(0)).any(|e| {
            i.element_type_names_and_ids(e)
                .unwrap_or_default()
                .iter()
                .any(|(ty, _)| TOOLKIT.contains(&ty.as_str()))
        })
    })
}

/// Pointer targets with no accessible element at or above them that has a label.
fn unlabelled(window: &slint::Window) -> Vec<String> {
    items(window)
        .into_iter()
        .filter(|i| i.downcast::<TouchArea>().is_some() && !in_toolkit(i))
        .filter(|touch| {
            let label = ancestry(touch)
                .find(|i| i.accessible_role() != AccessibleRole::None)
                .and_then(|i| i.accessible_string_property(AccessibleStringProperty::Label));
            label.is_none_or(|l| l.trim().is_empty())
        })
        .map(|i| name(&i))
        .collect()
}

#[test]
fn every_panel_at_200_percent_clips_no_text_and_every_control_is_labelled() {
    let _guard = init();
    // The pseudo-locale's strings are 30 percent longer, as a translation's may be (ADR 0220).
    for locale in ["en", "pseudo"] {
        check_windows(locale);
    }
    ceteris_app::strings::set_locale("en").unwrap();
    check_comparison();
}

/// #1147: the branches panel shows the comparison's verdict for each outcome, a flagged one in
/// the accent, beside the ten-year mark. Slint's testing platform is per thread, so it runs in
/// the test that sets it up.
fn check_comparison() {
    let app = every_panel("en");
    app.window().set_size(LogicalSize::new(1280.0, 800.0));
    app.show().unwrap();
    // every text item, those the panel's scroll area holds below its fold included
    let root = ItemRc::new_root(WindowInner::from_pub(app.window()).component());
    let mut all = Vec::new();
    root.visit_descendants(|item| {
        all.push(item.clone());
        std::ops::ControlFlow::<()>::Continue(())
    });
    let texts: Vec<(String, slint::Brush)> = all
        .into_iter()
        .filter_map(|i| {
            if let Some(t) = i.downcast::<SimpleText>() {
                let t = t.as_pin_ref();
                return Some((t.text().to_string(), t.color()));
            }
            let t = i.downcast::<ComplexText>()?;
            let t = t.as_pin_ref();
            Some((t.text().to_string(), t.color()))
        })
        .collect();
    let shown = |text: &str| texts.iter().filter(|(t, _)| t == text).count();
    assert_eq!(shown("Exporter output"), 1, "{texts:?}");
    assert_eq!(shown("Flagged"), 1);
    assert_eq!(shown("Agrees"), 4);
    assert_eq!(shown("Ten years: still adjusting"), 1);
    let colour = |text: &str| texts.iter().find(|(t, _)| t == text).unwrap().1.clone();
    assert_ne!(colour("Flagged"), colour("Agrees"));
    app.hide().unwrap();
}

fn check_windows(locale: &str) {
    let app = every_panel(locale);
    let size = LogicalSize::new(1280.0, 800.0);
    for (scale, high_contrast) in [(1.0, false), (2.0, false), (2.0, true)] {
        let tokens = app.global::<Tokens>();
        tokens.set_scale(scale);
        tokens.set_high_contrast(high_contrast);
        app.window().set_size(size);
        app.show().unwrap();
        let squeezed = clipped(app.window());
        assert!(
            squeezed.is_empty(),
            "{locale} at {}%: {} clipped:\n{}",
            scale * 100.0,
            squeezed.len(),
            squeezed.join("\n")
        );
    }
    let missing = unlabelled(app.window());
    assert!(
        missing.is_empty(),
        "{locale}: {} controls without an accessible label:\n{}",
        missing.len(),
        missing.join("\n")
    );
    app.hide().unwrap();

    let setup = SetupWindow::new().unwrap();
    install_strings(&setup.global::<Strings>(), &bundle(locale));
    // The fixture with every status a row can show and too little disk, the longest lines.
    let mut fixture = setup::fixture();
    fixture.sources[0].name = "Global Administrative Areas (GADM 4.1)".into();
    fixture.sources[2].state = setup::State::Wrong;
    fixture.free = 1_000_000;
    show_setup(&setup, &fixture);
    setup.set_message(s("Building the pack: 3 of 11 sources"));
    for scale in [1.0, 2.0] {
        setup.global::<Tokens>().set_scale(scale);
        setup.window().set_size(LogicalSize::new(760.0, 640.0));
        setup.show().unwrap();
        let mut problems = clipped(setup.window());
        problems.extend(unlabelled(setup.window()));
        assert!(
            problems.is_empty(),
            "setup, {locale} at {}%:\n{}",
            scale * 100.0,
            problems.join("\n")
        );
    }
    setup.hide().unwrap();
}
