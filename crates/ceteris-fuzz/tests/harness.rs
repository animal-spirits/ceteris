#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The fuzz harnesses on stable: the shipped scenarios and a sample tape and manifest as seeds,
//! each seed mutated by truncation and byte flips, then arbitrary strings.

use std::path::Path;

use ceteris_fuzz::{interventions, manifest, scenario, tape};
use proptest::prelude::*;

const TAPE: &str = "date,family,target,value\n\
    2000-03,policy,tariff.0.1.0,0.1\n\
    # comment\n\
    2001-01,shocks,drought.3,1\n\
    2002-06,policy,ntb.1.0.1,2.5\n";

const MANIFEST: &str = "0000000000000000000000000000000000000000000000000000000000000000\n\
    3\n\
    ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff\n";

fn scenarios() -> Vec<Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenarios");
    let mut out: Vec<Vec<u8>> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .map(|p| std::fs::read(p).unwrap())
        .collect();
    out.sort();
    assert!(out.len() >= 3, "scenario seeds missing");
    out
}

fn all(data: &[u8]) {
    scenario(data);
    interventions(data);
    tape(data);
    manifest(data);
}

#[test]
fn seeds_pass_whole() {
    for s in scenarios() {
        all(&s);
    }
    all(TAPE.as_bytes());
    all(MANIFEST.as_bytes());
}

#[test]
fn seeds_pass_truncated_at_every_byte() {
    let mut seeds = scenarios();
    seeds.push(TAPE.as_bytes().to_vec());
    seeds.push(MANIFEST.as_bytes().to_vec());
    for s in &seeds {
        for n in 0..s.len() {
            all(&s[..n]);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn flipped_seeds_pass(which in 0usize..5, flips in proptest::collection::vec((any::<usize>(), any::<u8>()), 1..8)) {
        let mut seeds = scenarios();
        seeds.push(TAPE.as_bytes().to_vec());
        seeds.push(MANIFEST.as_bytes().to_vec());
        let mut s = seeds[which % seeds.len()].clone();
        for (i, b) in flips {
            let n = s.len();
            s[i % n] = b;
        }
        all(&s);
    }

    #[test]
    fn arbitrary_text_passes(t in "\\PC{0,400}") {
        all(t.as_bytes());
    }

    #[test]
    fn arbitrary_bytes_pass(b in proptest::collection::vec(any::<u8>(), 0..400)) {
        all(&b);
    }
}
