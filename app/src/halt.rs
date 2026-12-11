//! The repro bundle of a halt and the report-a-problem flow (ADR 0214). The bundle has the
//! format of `ceteris run`'s, so `ceteris replay` reproduces a run's halt; it adds the pack hash,
//! the build, the scenario file and the log tail. A process-wide panic hook writes one from any
//! thread. Nothing is uploaded: the person attaches the bundle to a GitHub issue.

use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::sim::Halt;

const BUNDLE_FILE: &str = "bundle.txt";
const SCENARIO_FILE: &str = "scenario.toml";
const LOG_TAIL_FILE: &str = "log-tail.txt";
const LOG_TAIL_LINES: usize = 200;
const ISSUES_URL: &str = "https://github.com/animal-spirits/ceteris/issues/new";
/// Keeps the URL well under the length browsers and GitHub accept.
const MAX_DETAIL_CHARS: usize = 600;
/// The sim thread's name; its panics become halts the window shows, which write the bundle.
pub const SIM_THREAD: &str = "sim";

/// What a bundle records about the run besides its halt.
#[derive(Debug, Clone)]
pub struct Context {
    pub pack: PathBuf,
    /// SHA-256 of the pack's `manifest.json`, which lists every file of the pack by hash.
    pub pack_hash: String,
    pub scenario: Option<PathBuf>,
    pub logs: PathBuf,
}

impl Context {
    pub fn new(pack: &Path, scenario: Option<PathBuf>, logs: PathBuf) -> Self {
        let pack_hash = std::fs::read(pack.join("manifest.json")).map_or_else(
            |_| "unknown".into(),
            |bytes| format!("{:x}", Sha256::digest(bytes)),
        );
        Self {
            pack: pack.to_owned(),
            pack_hash,
            scenario,
            logs,
        }
    }
}

static CONTEXT: OnceLock<Context> = OnceLock::new();
/// The last tick the run stepped, for a bundle written outside the sim thread.
static TICK: AtomicU32 = AtomicU32::new(0);

pub fn set_tick(tick: u32) {
    TICK.store(tick, Ordering::Relaxed);
}

/// Where bundles go: beside the log.
pub fn bundle_root(ctx: &Context) -> PathBuf {
    ctx.logs.join("bundles")
}

/// Sets the context and a panic hook that logs every panic and, for a thread other than the
/// sim's, writes a bundle and prints where it is and the prefilled issue URL.
pub fn install(ctx: Context) {
    let _ = CONTEXT.set(ctx);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        on_panic(info);
        previous(info);
    }));
}

pub fn context() -> Option<&'static Context> {
    CONTEXT.get()
}

fn on_panic(info: &PanicHookInfo<'_>) {
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("unnamed");
    let location = info
        .location()
        .map_or_else(String::new, |l| format!(" at {}:{}", l.file(), l.line()));
    tracing::error!("panic on thread {name}{location}: {}", payload(info));
    if name == SIM_THREAD {
        return;
    }
    let Some(ctx) = CONTEXT.get() else {
        return;
    };
    let halt = Halt {
        tick: TICK.load(Ordering::Relaxed),
        kind: "panic".into(),
        detail: format!("thread {name}{location}: {}", payload(info)),
    };
    match write_bundle(&bundle_root(ctx), ctx, &halt) {
        Ok(dir) => eprintln!(
            "Ceteris stopped. Repro bundle: {}\nReport it: {}",
            dir.display(),
            issue_url(&halt)
        ),
        Err(e) => eprintln!("could not write the repro bundle: {e}"),
    }
}

fn payload(info: &PanicHookInfo<'_>) -> String {
    let p = info.payload();
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".into())
}

/// Writes the bundle of `halt` under the installed context's root.
pub fn write_current(halt: &Halt) -> Result<PathBuf, String> {
    let ctx = context().ok_or_else(|| "no bundle context".to_string())?;
    write_bundle(&bundle_root(ctx), ctx, halt)
}

/// Writes `root/halt-<unix seconds>-<tick>/` with `bundle.txt`, the scenario file if the run
/// has one, and the log tail, and returns the folder.
pub fn write_bundle(root: &Path, ctx: &Context, halt: &Halt) -> Result<PathBuf, String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dir = root.join(format!("halt-{secs}-{}", halt.tick));
    let err = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    std::fs::create_dir_all(&dir).map_err(|e| err(&dir, e))?;
    // No one else may be able to plant links in the folders the bundle is written to.
    ceteris_run::cache::check_private(&dir)?;
    let mut text = format!(
        "ceteris-bundle 1\nengine={}\nbuild={}\npack-hash={}\narg=--pack\narg={}\n\
         arg=--ticks\narg={}\n",
        env!("CARGO_PKG_VERSION"),
        ceteris_run::engine_id(),
        ctx.pack_hash,
        ctx.pack.display(),
        halt.tick,
    );
    if let Some(scenario) = &ctx.scenario {
        let to = dir.join(SCENARIO_FILE);
        std::fs::copy(scenario, &to).map_err(|e| err(scenario, e))?;
        text.push_str(&format!("scenario={SCENARIO_FILE}\n"));
    }
    text.push_str(&format!(
        "log-tail={LOG_TAIL_FILE}\nhalt-tick={}\nhalt-invariant={}\nhalt-detail={}\n",
        halt.tick,
        halt.kind,
        halt.detail.replace('\n', " "),
    ));
    let tail = dir.join(LOG_TAIL_FILE);
    std::fs::write(&tail, crate::log::tail(&ctx.logs, LOG_TAIL_LINES))
        .map_err(|e| err(&tail, e))?;
    let file = dir.join(BUNDLE_FILE);
    std::fs::write(&file, text).map_err(|e| err(&file, e))?;
    Ok(dir)
}

/// A prefilled new-issue URL. It carries the halt record, engine version and platform, no paths.
pub fn issue_url(halt: &Halt) -> String {
    let title = format!("Halt at tick {}: {}", halt.tick, halt.kind);
    let body = format!(
        "Halt record\n\n- tick: {}\n- kind: {}\n- detail: {}\n- engine: {}\n- platform: {}-{}\n\n\
         Attach the bundle folder's files (`bundle.txt`, `log-tail.txt`, any `scenario.toml`).\n",
        halt.tick,
        halt.kind,
        halt.detail
            .replace('\n', " ")
            .chars()
            .take(MAX_DETAIL_CHARS)
            .collect::<String>(),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    format!(
        "{ISSUES_URL}?title={}&body={}",
        percent_encode(&title),
        percent_encode(&body)
    )
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Opens a folder or URL with the platform's opener.
pub fn open(target: &str) -> Result<(), String> {
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(target)
        .spawn()
        .map(drop)
        .map_err(|e| format!("{opener}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn halt() -> Halt {
        Halt {
            tick: 7,
            kind: "injected".into(),
            detail: "a b\nc".into(),
        }
    }

    fn context(root: &Path, scenario: Option<PathBuf>) -> Context {
        let pack = root.join("pack");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(pack.join("manifest.json"), "{}").unwrap();
        Context::new(&pack, scenario, root.join("logs"))
    }

    #[test]
    fn bundle_has_the_cli_format() {
        let root = tempfile::tempdir().unwrap();
        let ctx = context(root.path(), None);
        let dir = write_bundle(&bundle_root(&ctx), &ctx, &halt()).unwrap();
        let text = std::fs::read_to_string(dir.join(BUNDLE_FILE)).unwrap();
        assert!(text.starts_with("ceteris-bundle 1\nengine="));
        let pack = ctx.pack.display();
        assert!(text.contains(&format!("arg=--pack\narg={pack}\narg=--ticks\narg=7\n")));
        assert!(text.ends_with("halt-tick=7\nhalt-invariant=injected\nhalt-detail=a b c\n"));
        assert!(!text.contains("scenario="));
    }

    #[test]
    fn bundle_has_pack_hash_build_scenario_and_log_tail() {
        let root = tempfile::tempdir().unwrap();
        let scenario = root.path().join("run.toml");
        std::fs::write(&scenario, "pack_hash = \"abc\"\n").unwrap();
        let ctx = context(root.path(), Some(scenario));
        std::fs::create_dir_all(&ctx.logs).unwrap();
        std::fs::write(ctx.logs.join("ceteris.log"), "started\n").unwrap();
        let dir = write_bundle(&bundle_root(&ctx), &ctx, &halt()).unwrap();
        let text = std::fs::read_to_string(dir.join(BUNDLE_FILE)).unwrap();
        // SHA-256 of "{}".
        let hash = "44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";
        assert!(text.contains(&format!("\npack-hash={hash}\n")));
        assert!(text.contains(&format!("\nbuild={}\n", ceteris_run::engine_id())));
        assert!(text.contains("\nscenario=scenario.toml\nlog-tail=log-tail.txt\n"));
        let read = |f| std::fs::read_to_string(dir.join(f)).unwrap();
        assert_eq!(read(SCENARIO_FILE), "pack_hash = \"abc\"\n");
        assert_eq!(read(LOG_TAIL_FILE), "started\n");
    }

    #[test]
    fn a_pack_without_a_manifest_has_an_unknown_hash() {
        let root = tempfile::tempdir().unwrap();
        let ctx = Context::new(root.path(), None, root.path().join("logs"));
        assert_eq!(ctx.pack_hash, "unknown");
    }

    #[test]
    fn issue_url_is_encoded_and_has_no_path() {
        let url = issue_url(&halt());
        assert!(url.starts_with("https://github.com/animal-spirits/ceteris/issues/new?title=Halt%20at%20tick%207%3A%20injected&body="));
        assert!(!url.contains(' ') && !url.contains('\n'));
    }

    #[test]
    fn issue_url_encodes_unicode_and_reserved_and_caps_length() {
        let mut h = halt();
        h.detail = format!("é&=#?+/ {}", "x".repeat(5000));
        let url = issue_url(&h);
        assert!(url.contains("%C3%A9%26%3D%23%3F%2B%2F%20"));
        assert!(url.is_ascii() && url.len() < 2500);
        let query = url.split_once('?').unwrap().1;
        assert_eq!(query.matches('&').count(), 1);
    }

    #[test]
    fn issue_url_has_version_and_platform() {
        let url = issue_url(&halt());
        assert!(url.contains(&percent_encode(&format!(
            "- engine: {}\n- platform: {}-{}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH
        ))));
    }
}
