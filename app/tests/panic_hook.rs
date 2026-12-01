//! The process-wide panic hook (ADR 0214): a panic on any thread but the sim's is logged and
//! writes a repro bundle with the log tail; a sim-thread panic is only logged, since it becomes
//! a halt the window shows.

use ceteris_app::halt::{self, Context, SIM_THREAD};

fn panic_on(name: &str) {
    let joined = std::thread::Builder::new()
        .name(name.into())
        .spawn(|| panic!("planted"))
        .unwrap()
        .join();
    assert!(joined.is_err());
}

#[test]
fn a_panic_off_the_sim_thread_writes_a_bundle_with_the_log_tail() {
    let root = tempfile::tempdir().unwrap();
    let logs = root.path().join("logs");
    ceteris_app::log::init(&logs).unwrap();
    let ctx = Context::new(root.path(), None, logs.clone());
    let bundles = halt::bundle_root(&ctx);
    halt::install(ctx);
    halt::set_tick(12);

    panic_on(SIM_THREAD);
    assert!(!bundles.exists());
    let log = std::fs::read_to_string(logs.join("ceteris.log")).unwrap();
    assert!(log.contains("panic on thread sim at"), "{log}");

    panic_on("ui");
    let dirs: Vec<_> = std::fs::read_dir(&bundles).unwrap().collect();
    assert_eq!(dirs.len(), 1);
    let dir = dirs[0].as_ref().unwrap().path();
    let text = std::fs::read_to_string(dir.join("bundle.txt")).unwrap();
    assert!(text.contains("\npack-hash=unknown\n"), "{text}");
    assert!(text.contains("\nhalt-tick=12\nhalt-invariant=panic\nhalt-detail=thread ui at "));
    assert!(text.ends_with(": planted\n"), "{text}");
    let tail = std::fs::read_to_string(dir.join("log-tail.txt")).unwrap();
    assert!(tail.contains("panic on thread sim at") && tail.contains("panic on thread ui at"));
}
