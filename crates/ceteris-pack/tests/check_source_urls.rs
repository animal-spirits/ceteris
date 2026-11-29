//! scripts/check_source_urls.sh flags size drift, hash drift and dead URLs, and skips manual files.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;

use ceteris_pack::sources::workspace_root;

fn serve(body: &'static [u8]) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let mut buf = [0u8; 2048];
            let n = s.read(&mut buf).unwrap_or(0);
            let found = buf[..n].starts_with(b"HEAD /f") || buf[..n].starts_with(b"GET /f");
            let head = if found { "200 OK" } else { "404 Not Found" };
            let len = if found { body.len() } else { 0 };
            let _ = write!(
                s,
                "HTTP/1.1 {head}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n"
            );
            if found && buf[..n].starts_with(b"GET") {
                let _ = s.write_all(body);
            }
        }
    });
    port
}

fn entry(name: &str, sha: &str, bytes: usize, path: &str, port: u16, extra: &str) -> String {
    format!(
        "[[file]]\nsource = \"x\"\nname = \"{name}\"\nsha256 = \"{sha}\"\nbytes = {bytes}\nurl = \"http://127.0.0.1:{port}/{path}\"\n{extra}\n"
    )
}

#[test]
fn drift_and_dead_urls_are_reported() {
    if ["curl", "python3"]
        .iter()
        .any(|t| Command::new(t).arg("--version").output().is_err())
    {
        return;
    }
    // sha256 of "hello"
    let sha = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    let port = serve(b"hello");
    let manifest = [
        entry("good", sha, 5, "f", port, ""),
        entry("size", sha, 9, "f", port, ""),
        entry("hash", &"0".repeat(64), 5, "f", port, ""),
        entry("gone", sha, 5, "none", port, ""),
        entry("hand", sha, 5, "none", port, "manual = true"),
    ]
    .concat();
    let dir = std::env::temp_dir().join(format!("check_source_urls_{port}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.toml");
    std::fs::write(&path, manifest).unwrap();

    let out = Command::new(workspace_root().join("scripts/check_source_urls.sh"))
        .arg(&path)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    for line in [
        "ok good",
        "DRIFT size size 9 -> 5",
        "DRIFT hash sha256",
        "FAIL gone http 404",
    ] {
        assert!(
            text.lines().any(|l| l == line),
            "missing {line:?} in {text}"
        );
    }
    assert!(!text.contains("hand"), "{text}");
    std::fs::remove_dir_all(&dir).unwrap();
}
