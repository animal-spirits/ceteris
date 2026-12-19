//! The first-run path against a local HTTP server: mirror fallback, resuming, manual files and
//! the setup run with the upstream host unreachable (ADR 0215).

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use ceteris_pack::fetch::{self, Entry, Status};
use ceteris_pack::setup;
use sha2::{Digest, Sha256};

const BODY: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const DEAD: &str = "http://127.0.0.1:9";

fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Server {
    base: String,
    /// The Range header of each request to `/flaky`, in order.
    ranges: Arc<Mutex<Vec<Option<String>>>>,
}

/// `/file` serves BODY; `/wrong` serves other bytes; `/flaky` cuts the first full response short
/// and honours `Range` afterwards.
fn serve() -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&ranges);
    let flaky_hits = AtomicUsize::new(0);
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = Vec::new();
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                request.push(byte[0]);
            }
            let text = String::from_utf8_lossy(&request).into_owned();
            let range = text.lines().find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("range: bytes=")
                    .and_then(|r| r.strip_suffix('-').map(str::to_owned))
            });
            let n = BODY.len();
            let response: Vec<u8> = if text.starts_with("GET /file ") {
                [
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n")
                        .as_bytes(),
                    BODY,
                ]
                .concat()
            } else if text.starts_with("GET /wrong ") {
                b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad".to_vec()
            } else if text.starts_with("GET /flaky ") {
                log.lock().unwrap().push(range.clone());
                flaky_hits.fetch_add(1, Ordering::SeqCst);
                match range.and_then(|r| r.parse::<usize>().ok()) {
                    Some(from) => [
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            n - from
                        )
                        .as_bytes(),
                        &BODY[from..],
                    ]
                    .concat(),
                    None => [
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n")
                            .as_bytes(),
                        &BODY[..10],
                    ]
                    .concat(),
                }
            } else {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            };
            let _ = stream.write_all(&response);
        }
    });
    Server { base, ranges }
}

fn entry(url: String, mirror: Option<String>) -> Entry {
    Entry {
        source: "a".into(),
        name: "f.bin".into(),
        sha256: Some(hex(BODY)),
        bytes: Some(BODY.len() as u64),
        url,
        mirror,
        optional: false,
        manual: false,
    }
}

#[test]
fn mirror_serves_when_upstream_is_missing_or_wrong() {
    let server = serve();
    for upstream in [format!("{DEAD}/file"), format!("{}/wrong", server.base)] {
        let cache = tempfile::tempdir().unwrap();
        let e = entry(upstream, Some(format!("{}/file", server.base)));
        let path = fetch::fetch(&e, cache.path()).unwrap();
        assert_eq!(fs::read(path).unwrap(), BODY);
    }
}

#[test]
fn both_hosts_failing_names_both() {
    let server = serve();
    let cache = tempfile::tempdir().unwrap();
    let e = entry(
        format!("{DEAD}/file"),
        Some(format!("{}/wrong", server.base)),
    );
    let message = fetch::fetch(&e, cache.path()).unwrap_err().to_string();
    assert!(
        message.contains("; mirror: f.bin: checksum mismatch"),
        "{message}"
    );
    assert!(!cache.path().join("f.bin.part").exists());
}

/// An interrupted transfer is tried again in the same run, resuming from the bytes it kept
/// (ADR 0864).
#[test]
fn interrupted_download_resumes_with_a_range_request() {
    let server = serve();
    let cache = tempfile::tempdir().unwrap();
    let e = entry(format!("{}/flaky", server.base), None);
    let path = fetch::fetch(&e, cache.path()).unwrap();
    assert_eq!(fs::read(path).unwrap(), BODY);
    assert_eq!(*server.ranges.lock().unwrap(), [None, Some("10".into())]);
    assert_eq!(fetch::status(&e, cache.path()).unwrap(), Status::Verified);
}

#[test]
fn wrong_manual_file_is_refused_with_the_expected_name_and_size() {
    let cache = tempfile::tempdir().unwrap();
    let drop = tempfile::tempdir().unwrap();
    let wrong = drop.path().join("f.bin");
    fs::write(&wrong, b"not it").unwrap();
    let e = entry("https://example.org/f".into(), None);
    let message = fetch::accept(&e, &wrong, cache.path()).unwrap_err();
    assert!(message.contains("expected f.bin (36 bytes)"), "{message}");
    assert!(!cache.path().join("f.bin").exists());
    fs::write(&wrong, BODY).unwrap();
    fetch::accept(&e, &wrong, cache.path()).unwrap();
    assert_eq!(fetch::status(&e, cache.path()).unwrap(), Status::Verified);
}

/// The desktop import matches a file by its digest, then copies it: the copy is checked against
/// that digest, so a file that changed in between is not installed.
#[test]
fn an_import_installs_only_bytes_that_match_the_digest_it_was_matched_by() {
    let cache = tempfile::tempdir().unwrap();
    let drop = tempfile::tempdir().unwrap();
    let source = drop.path().join("f.bin");
    fs::write(&source, b"changed after the digest").unwrap();
    let message = fetch::copy_into_cache(
        "f.bin",
        &source,
        cache.path(),
        &hex(BODY),
        BODY.len() as u64,
    )
    .unwrap_err();
    assert!(
        message.contains("changed while it was imported"),
        "{message}"
    );
    assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 0);
    fs::write(&source, BODY).unwrap();
    let path = fetch::copy_into_cache(
        "f.bin",
        &source,
        cache.path(),
        &hex(BODY),
        BODY.len() as u64,
    )
    .unwrap();
    assert_eq!(fs::read(path).unwrap(), BODY);
}

fn root_with(fetch_toml: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join(ceteris_pack::sources::CONFIG_DIR);
    fs::create_dir_all(&config).unwrap();
    fs::write(
        config.join("sources.toml"),
        "[[source]]\nid = \"a\"\nlicence = \"CC0-1.0\"\n",
    )
    .unwrap();
    fs::write(config.join("validation.toml"), "").unwrap();
    fs::write(config.join("fetch.toml"), fetch_toml).unwrap();
    root
}

#[test]
fn setup_and_fetch_reject_invalid_cache_names() {
    for name in [
        "",
        "/absolute.bin",
        "../outside.bin",
        "sub/../file.bin",
        "sub//file.bin",
        r"sub\file.bin",
    ] {
        let root = root_with(&format!(
            "[[file]]\nsource = 'a'\nname = '{name}'\nurl = '{DEAD}/file'\noptional = true\n"
        ));
        let setup_error = setup::run(root.path(), None, 0, &mut Vec::new()).unwrap_err();
        let fetch_error = fetch::run(root.path(), false).unwrap_err();
        assert!(setup_error.contains("invalid cache name"), "{setup_error}");
        assert_eq!(fetch_error, setup_error);
        assert!(!root.path().join(fetch::CACHE_DIR).exists());
    }
}

#[cfg(unix)]
#[test]
fn setup_and_fetch_reject_linked_workspace_cache() {
    use std::os::unix::fs::symlink;

    for name in ["data", fetch::CACHE_DIR] {
        let root = root_with("");
        let link = root.path().join(name);
        let other = tempfile::tempdir().unwrap();
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        symlink(other.path(), &link).unwrap();
        let setup_error = setup::run(root.path(), None, 0, &mut Vec::new()).unwrap_err();
        assert!(setup_error.contains("without links"), "{setup_error}");
        let fetch_error = fetch::run(root.path(), false).unwrap_err();
        assert!(fetch_error.contains("without links"), "{fetch_error}");
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 0);
    }
}

#[cfg(unix)]
#[test]
fn cache_operations_reject_links_in_entry_paths() {
    use std::os::unix::fs::symlink;

    let outside = tempfile::tempdir().unwrap();
    let source = outside.path().join("fixture.bin");
    fs::write(&source, BODY).unwrap();
    for (name, link, target) in [
        ("nested/f.bin", "nested", outside.path().to_owned()),
        ("f.bin", "f.bin", source.clone()),
        ("f.bin", "f.bin.part", outside.path().join("absent")),
    ] {
        let cache = tempfile::tempdir().unwrap();
        symlink(&target, cache.path().join(link)).unwrap();
        let e = Entry {
            name: name.into(),
            ..entry(format!("{DEAD}/file"), None)
        };
        let error = fetch::status(&e, cache.path()).unwrap_err();
        assert!(error.to_string().contains("without links"), "{error}");
        let error = fetch::fetch(&e, cache.path()).unwrap_err();
        assert!(error.to_string().contains("without links"), "{error}");
        assert!(
            fs::symlink_metadata(cache.path().join(link))
                .unwrap()
                .is_symlink()
        );
    }
    let cache = tempfile::tempdir().unwrap();
    let e = entry(format!("{DEAD}/file"), None);
    fs::hard_link(&source, cache.path().join(&e.name)).unwrap();
    fetch::accept(&e, &source, cache.path()).unwrap();
    assert_eq!(fs::read(&source).unwrap(), BODY);
    assert_eq!(fs::read(cache.path().join(&e.name)).unwrap(), BODY);
}

#[test]
fn setup_completes_from_the_archive_and_the_drop_folder() {
    let server = serve();
    let (sha, n) = (hex(BODY), BODY.len());
    let toml = format!(
        "[[file]]\nsource = \"a\"\nname = \"auto.bin\"\nsha256 = \"{sha}\"\nbytes = {n}\nurl = \"{DEAD}/file\"\nmirror = \"{}/file\"\n\n\
         [[file]]\nsource = \"a\"\nname = \"hand.bin\"\nsha256 = \"{sha}\"\nbytes = {n}\nurl = \"https://example.org/hand\"\nmanual = true\n",
        server.base
    );
    let root = root_with(&toml);
    let cache = root.path().join(fetch::CACHE_DIR);
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("auto.bin"), b"wrong cached file").unwrap();
    let drop = tempfile::tempdir().unwrap();
    let mut out = Vec::new();

    // Setup replaces the wrong automatic file and asks for the missing manual file.
    assert!(!setup::run(root.path(), Some(drop.path()), 0, &mut out).unwrap());
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains("hand.bin: the host rejects scripted downloads"),
        "{text}"
    );
    assert!(text.contains("(36 bytes) in a browser"), "{text}");
    assert!(text.contains("1 of 2 files ready"), "{text}");

    fs::write(drop.path().join("hand.bin"), BODY).unwrap();
    let mut out = Vec::new();
    assert!(setup::run(root.path(), Some(drop.path()), 0, &mut out).unwrap());
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("2 of 2 files ready")
    );
}

#[test]
fn setup_stops_when_the_disk_is_too_small() {
    let root = root_with("");
    let error = setup::run(root.path(), None, u64::MAX / 2, &mut Vec::new()).unwrap_err();
    assert!(error.starts_with("not enough disk space in "), "{error}");
}

#[test]
fn archive_stages_only_verified_mirror_ok_files() {
    let root = tempfile::tempdir().unwrap();
    let config = root.path().join(ceteris_pack::sources::CONFIG_DIR);
    fs::create_dir_all(&config).unwrap();
    let source = |id: &str, policy: &str, commercial: bool| {
        format!(
            "[[source]]\nid = \"{id}\"\nname = \"{id} data\"\nprovider = \"Agency\"\n\
             licence = \"CC-BY-4.0\"\nlicence_url = \"https://example.org/licence\"\n\
             attribution = \"Agency: {id}\"\npolicy = \"{policy}\"\n\
             commercial_use = {commercial}\nconfidence = \"high\"\n"
        )
    };
    fs::write(
        config.join("sources.toml"),
        [
            source("open", "bundle", true),
            source("aggregates", "bundle-aggregates", true),
            source("noncommercial", "bundle", false),
            source("user", "fetch", true),
        ]
        .join("\n"),
    )
    .unwrap();
    fs::write(config.join("validation.toml"), "").unwrap();
    let (sha, n) = (hex(BODY), BODY.len());
    let file = |source: &str, name: &str| {
        format!(
            "[[file]]\nsource = \"{source}\"\nname = \"{name}\"\nsha256 = \"{sha}\"\nbytes = {n}\nurl = \"{DEAD}/{name}\"\n"
        )
    };
    fs::write(
        config.join("fetch.toml"),
        [
            file("open", "dir/open.bin"),
            file("aggregates", "aggregates.bin"),
            file("noncommercial", "nc.bin"),
            file("user", "user.bin"),
        ]
        .join("\n"),
    )
    .unwrap();
    assert_eq!(
        ceteris_pack::sources::mirror_ok(root.path()).unwrap(),
        ["open".to_owned()].into()
    );

    let cache = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let all = BTreeSet::new();
    let error = setup::stage_archive(root.path(), cache.path(), out.path(), &all).unwrap_err();
    assert!(error.contains("dir/open.bin: missing"), "{error}");

    fs::create_dir_all(cache.path().join("dir")).unwrap();
    for name in ["dir/open.bin", "aggregates.bin", "nc.bin", "user.bin"] {
        fs::write(cache.path().join(name), BODY).unwrap();
    }
    assert_eq!(
        setup::stage_archive(root.path(), cache.path(), out.path(), &all).unwrap(),
        (1, n as u64)
    );
    assert_eq!(fs::read(out.path().join("dir__open.bin")).unwrap(), BODY);
    let notice = fs::read_to_string(out.path().join(setup::NOTICE)).unwrap();
    assert!(notice.contains("Agency: open"), "{notice}");
    assert!(!notice.contains("Agency: user"), "{notice}");
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 2);

    let named = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<BTreeSet<_>>();
    let error = setup::stage_archive(
        root.path(),
        cache.path(),
        out.path(),
        &named(&["open", "user"]),
    )
    .unwrap_err();
    assert!(error.contains("user") && !error.contains("open"), "{error}");
    let only = tempfile::tempdir().unwrap();
    assert_eq!(
        setup::stage_archive(root.path(), cache.path(), only.path(), &named(&["open"])).unwrap(),
        (1, n as u64)
    );
}

/// The archive carries only what the licence lets anyone redistribute, so a mirror URL is allowed
/// only on a file of a `mirror_ok` source.
#[test]
fn mirrors_point_only_at_mirror_ok_sources() {
    let root = ceteris_pack::sources::workspace_root();
    let ok = ceteris_pack::sources::mirror_ok(&root).unwrap();
    assert!(!ok.is_empty());
    let wrong: Vec<String> = fetch::entries(&root)
        .unwrap()
        .into_iter()
        .filter(|e| e.mirror.is_some() && !ok.contains(&e.source))
        .map(|e| e.name)
        .collect();
    assert!(
        wrong.is_empty(),
        "mirror on a non-redistributable file: {wrong:?}"
    );
}

/// The archive is flat (Zenodo stores files by name), so a mirror URL ends with the file's
/// archive name, and no two cached files share one.
#[test]
fn mirror_urls_end_with_the_files_archive_name() {
    let root = ceteris_pack::sources::workspace_root();
    let entries = fetch::entries(&root).unwrap();
    let mut seen = std::collections::BTreeSet::new();
    for e in &entries {
        let name = setup::archive_name(&e.name);
        if let Some(mirror) = &e.mirror {
            assert!(
                mirror.ends_with(&format!("/{name}")),
                "{}: {mirror}",
                e.name
            );
        }
        assert!(seen.insert(name), "{} collides once flattened", e.name);
    }
}
