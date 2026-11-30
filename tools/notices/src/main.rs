//! `notices --manifest-path FILE... [--include LABEL=FILE]... --out FILE`: the third-party
//! notices of the shipped binaries of each workspace (ADR 0217, #790).

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

fn run() -> Result<(), String> {
    let mut manifests = Vec::new();
    let mut extra = Vec::new();
    let mut out = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--manifest-path" => manifests.push(PathBuf::from(value()?)),
            "--include" => {
                let v = value()?;
                let (label, path) = v.split_once('=').ok_or("--include wants LABEL=FILE")?;
                let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
                extra.push((label.to_string(), text));
            }
            "--out" => out = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let out = out.ok_or("--out is required")?;
    if manifests.is_empty() {
        return Err("at least one --manifest-path".into());
    }
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut all = BTreeSet::new();
    for m in &manifests {
        let o = Command::new(&cargo)
            .args([
                "metadata",
                "--format-version",
                "1",
                "--locked",
                "--manifest-path",
            ])
            .arg(m)
            .output()
            .map_err(|e| format!("cargo metadata: {e}"))?;
        if !o.status.success() {
            return Err(format!(
                "cargo metadata {}: {}",
                m.display(),
                String::from_utf8_lossy(&o.stderr)
            ));
        }
        let json = serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())?;
        all.extend(ceteris_notices::packages(&json)?);
    }
    let all: Vec<_> = all.into_iter().collect();
    std::fs::write(&out, ceteris_notices::render(&all, &extra)?)
        .map_err(|e| format!("{}: {e}", out.display()))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("notices: {e}");
            ExitCode::FAILURE
        }
    }
}
