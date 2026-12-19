//! ADR 0158 tests on the repository's own spec and on a fixture.

use std::fs;
use std::path::Path;

fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

#[test]
fn every_pedia_page_names_a_source_file_and_commit() {
    let pedia = ceteris_pedia::build(repo()).unwrap();
    assert!(pedia.pages.len() > 500, "{} pages", pedia.pages.len());
    let out = tempfile::tempdir().unwrap();
    ceteris_pedia::write(&pedia, out.path(), "abc1234").unwrap();
    for p in pedia.pages.values() {
        let file = p.source.split(':').next().unwrap();
        assert!(repo().join(file).is_file(), "{}: no file {file}", p.id);
        let text = fs::read_to_string(out.path().join(ceteris_pedia::file_name(&p.id))).unwrap();
        assert!(
            text.ends_with(&format!("Source: `{}` at abc1234\n", p.source)),
            "{}",
            p.id
        );
        for l in &p.links {
            assert!(pedia.pages.contains_key(l), "{} links to {l}", p.id);
        }
    }
    let index = fs::read_to_string(out.path().join("index.md")).unwrap();
    for t in &pedia.terms {
        let link = format!("[{}]({})", t.name, ceteris_pedia::file_name(&t.page));
        assert!(index.contains(&link), "{link}");
    }
}

#[test]
fn a_parameter_page_carries_its_deciding_adrs() {
    let pedia = ceteris_pedia::build(repo()).unwrap();
    let crn = &pedia.pages["§14.4"];
    assert!(crn.links.iter().any(|l| l.starts_with("ADR ")), "{crn:?}");
}

fn fixture(term_page: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let put = |rel: &str, text: &str| {
        let p = root.path().join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    put(
        "spec/14.md",
        "## 14. Engine\n\n### 14.4 Common random numbers\n\nSee ADR 0001.\n",
    );
    put(
        "spec/rows.toml",
        "[[entry]]\nrows = \"0001\"\ntopic = \"[CRN](../rfcs/0001-crn.md)\"\nsections = \"14.4\"\nstatus = \"accepted\"\n",
    );
    put("rfcs/0001-crn.md", "# 0001. CRN\n");
    put(
        ceteris_pedia::DISPUTED,
        "[area.B01]\nname = \"A\"\nkind = \"buffer\"\nheld_by = \"UN\"\nclaimed_by = []\nat_origin = \"A buffer.\"\n",
    );
    put(
        "docs/pedia/terms.toml",
        &format!("[[term]]\nname = \"CRN\"\npage = \"{term_page}\"\n"),
    );
    root
}

#[test]
fn build_fails_on_a_dangling_term_link() {
    assert!(ceteris_pedia::build(fixture("§14.4").path()).is_ok());
    let err = ceteris_pedia::build(fixture("§14.9").path()).unwrap_err();
    assert!(err.contains("term 'CRN' links to §14.9"), "{err}");
}
