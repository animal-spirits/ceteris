//! The Linux release stage (scripts/package_app.sh, RFC 0334) ships a valid desktop entry, a
//! hicolor icon ladder built from files that exist in the repository, and the generated notices
//! and credits (ADR 0217).

use std::path::Path;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

fn read(rel: &str) -> String {
    std::fs::read_to_string(Path::new(ROOT).join(rel)).unwrap()
}

#[test]
fn desktop_entry_launches_the_app_binary_with_the_staged_icon() {
    let entry = read("release/linux/ceteris.desktop");
    let key = |k: &str| {
        entry
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{k}=")))
            .unwrap_or_else(|| panic!("missing {k}"))
    };
    assert_eq!(entry.lines().next(), Some("[Desktop Entry]"));
    assert_eq!(key("Type"), "Application");
    assert_eq!(key("Exec"), env!("CARGO_PKG_NAME"));
    assert_eq!(key("Icon"), "ceteris");
    assert!(key("Categories").ends_with(';'));
}

#[test]
fn staged_icon_sources_exist() {
    let script = read("scripts/package_app.sh");
    assert!(script.contains("hicolor/${n}x${n}/apps/ceteris.png"));
    for f in ["favicon-day-16", "favicon-day-32"]
        .into_iter()
        .map(String::from)
        .chain([64, 128, 256, 512].map(|n| format!("icon-carved-day-{n}")))
    {
        let p = format!("app/assets/identity/icons/{f}.png");
        assert!(Path::new(ROOT).join(&p).is_file(), "{p}");
    }
}

#[test]
fn linux_depots_include_subdirectories() {
    for d in ["x86_64", "aarch64"] {
        let v = read(&format!("release/steam/depot_linux-{d}.vdf"));
        assert!(v.contains("\"Recursive\" \"1\""), "{d}");
    }
}

#[test]
fn release_stages_notices_and_credits() {
    let script = read("scripts/package_app.sh");
    for staged in ["NOTICE", "THIRD-PARTY-NOTICES.txt", "DATA-CREDITS.txt"] {
        assert!(script.contains(staged), "{staged}");
    }
    for font in ["LICENSE-IBMPlex.txt", "LICENSE-SourceSerif4.md"] {
        assert!(script.contains(font), "{font}");
        assert!(
            Path::new(ROOT).join("app/ui/fonts").join(font).is_file(),
            "{font}"
        );
    }
}
