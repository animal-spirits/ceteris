//! The committed CI pack (`tests/fixtures/pack-ci`, RFC 0353): table hashes against
//! `tests/golden/pack-ci.txt`, the size cap, and no share-alike or validation-only sources.
//! A golden move is a reviewed event: regenerate with `ceteris pack subset` and edit both.
//! `econ_currencies` is held to the curated map besides (ADR 0525): each kept country's
//! periods as `currencies.toml` gives them, then the rest of world's own currency.

use std::fmt::Write;
use std::path::PathBuf;

use ceteris_pack::econ::currencies;
use ceteris_pack::subset::{Col, Table, read};
use sha2::{Digest, Sha256};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

const CAP_BYTES: u64 = 25 * 1_000_000;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> PathBuf {
    root().join("tests/fixtures/pack-ci")
}

#[test]
fn ci_pack_tables_match_golden() {
    let mut names: Vec<_> = std::fs::read_dir(fixture())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".arrow"))
        .collect();
    names.sort();
    let mut actual =
        String::from("# CI pack subset (ADR 0370): table sha256 of tests/fixtures/pack-ci\n");
    for n in names {
        let digest = Sha256::digest(std::fs::read(fixture().join(&n)).unwrap());
        writeln!(actual, "{n} {digest:x}").unwrap();
    }
    let golden = std::fs::read_to_string(root().join("tests/golden/pack-ci.txt")).unwrap();
    assert_eq!(golden, actual);
}

#[test]
fn ci_pack_is_under_cap_and_excludes_restricted_sources() {
    let size: u64 = std::fs::read_dir(fixture())
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    assert!(size <= CAP_BYTES, "{size} bytes over the cap");
    let manifest = std::fs::read_to_string(fixture().join("manifest.json")).unwrap();
    let sources = manifest.split("\"sources\"").nth(1).unwrap().to_lowercase();
    for banned in ["epr", "exiobase"] {
        assert!(
            !sources.contains(&format!("\"source\": \"{banned}")),
            "{banned} in manifest"
        );
    }
}

fn strings(t: &Table, name: &str) -> Vec<Option<String>> {
    match &t.cols[t.names.iter().position(|n| n == name).unwrap()] {
        Col::S(v) => v.clone(),
        _ => panic!("{name} is not utf8"),
    }
}

/// The CI pack's currency table, from `currencies.toml` and `config/subset_ci.toml`.
fn ci_currencies() -> [(&'static str, Vec<Option<String>>); 4] {
    let countries = read(&fixture().join("econ_countries.arrow")).unwrap();
    let map = currencies::parse(currencies::CONFIG, ORIGIN).unwrap();
    let mut cols: [(&str, Vec<Option<String>>); 4] = [
        ("country", Vec::new()),
        ("currency", Vec::new()),
        ("from", Vec::new()),
        ("to", Vec::new()),
    ];
    let mut push = |c: &str, p: &currencies::Period| {
        cols[0].1.push(Some(c.to_owned()));
        cols[1].1.push(Some(p.currency.clone()));
        cols[2].1.push(p.from.clone());
        cols[3].1.push(p.to.clone());
    };
    for code in strings(&countries, "code").into_iter().flatten() {
        let periods = match code.as_str() {
            "ROW" => vec![currencies::Period {
                currency: "ROW".into(),
                from: None,
                to: None,
            }],
            c => map[c].clone(),
        };
        for p in &periods {
            push(&code, p);
        }
    }
    cols
}

#[test]
fn ci_currencies_are_the_curated_map_and_the_rest_of_world() {
    let got = read(&fixture().join(currencies::TABLE)).unwrap();
    let want = ci_currencies();
    assert_eq!(got.names, want.map(|(n, _)| n.to_owned()));
    for (name, col) in ci_currencies() {
        assert_eq!(strings(&got, name), col, "{name}");
    }
}
