//! The in-app pedia (ADR 0158; `specs/release/SPEC.md`, Pedia): a page per register code, per
//! decision row and per numbered spec section, generated from `spec/` and `spec/rows.toml` at
//! build time, a page per disputed area (ADR 0222) from the pack's `disputed_2000.toml`, and the
//! app's terms, each naming the page its tooltip links to.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

use ceteris_rows as rows;
use regex::Regex;

/// The app's terms and the page each links to.
pub const TERMS: &str = "docs/pedia/terms.toml";
/// The disputed areas on 1 January 2000 (ADR 0222).
pub const DISPUTED: &str = "crates/ceteris-pack/config/disputed_2000.toml";

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub id: String,
    pub title: String,
    /// `file` or `file:line`, repository-relative.
    pub source: String,
    pub body: String,
    /// The spec section the page sits in; its deciding ADRs are the rows that list it.
    pub section: Option<String>,
    /// Ids of the pages the body names and of the deciding ADRs, sorted.
    pub links: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Term {
    pub name: String,
    pub page: String,
}

#[derive(Debug)]
pub struct Pedia {
    pub pages: BTreeMap<String, Page>,
    pub terms: Vec<Term>,
}

static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#{2,6}\s+(\d+(?:\.\d+)*)\.?\s+(.*)$").unwrap());
static ANY_HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s").unwrap());
static TOPIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[(.*)\]\(\.\./([^)\s]+)\)$").unwrap());
static CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[PSAHV]\d+[a-z]?\b").unwrap());

pub fn adr_id(id: rows::Id) -> String {
    format!("ADR {}", rows::fmt_id(id))
}

pub fn section_id(number: &str) -> String {
    format!("§{number}")
}

/// File name of page `id`: `ADR 0158` is `ADR-0158.md`, `§14.2` is `s14.2.md`.
pub fn file_name(id: &str) -> String {
    format!("{}.md", id.replace(' ', "-").replace('§', "s"))
}

fn line_of(source: &str) -> usize {
    source.rsplit(':').next().unwrap().parse().unwrap()
}

fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split(" | ").map(|c| c.trim().to_string()).collect()
}

/// A page per code in the first cell of a spec table row: its other cells under the table's
/// headers.
fn code_pages(file: &str, text: &str, out: &mut Vec<Page>) {
    let mut found = rows::Codes::new();
    rows::codes(text, &mut found, file);
    let lines: Vec<&str> = text.lines().collect();
    // The first line of the table each line is in, found in one pass.
    let mut table_top = Vec::with_capacity(lines.len());
    for i in 0..lines.len() {
        let continues = i > 0 && lines[i - 1].trim_start().starts_with('|');
        table_top.push(if continues { table_top[i - 1] } else { i });
    }
    let mut sections = Vec::new();
    section_pages(file, text, &mut sections);
    for (_, code, at) in found.into_values().flatten() {
        let ln = line_of(&at);
        let top = table_top[ln - 1];
        let headers = cells(lines[top]);
        let row = cells(lines[ln - 1]);
        let body = headers
            .iter()
            .zip(&row)
            .skip(1)
            .map(|(h, c)| format!("**{h}:** {c}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let section = sections
            .iter()
            .rev()
            .find(|s| line_of(&s.source) < ln)
            .and_then(|s| s.section.clone());
        out.push(Page {
            id: code,
            title: row.get(1).cloned().unwrap_or_default(),
            source: at,
            body,
            section,
            links: vec![],
        });
    }
}

/// A page per numbered heading: its text up to the next heading.
fn section_pages(file: &str, text: &str, out: &mut Vec<Page>) {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let Some(c) = HEADING.captures(line) else {
            continue;
        };
        let end = lines[i + 1..]
            .iter()
            .position(|l| ANY_HEADING.is_match(l))
            .map_or(lines.len(), |k| i + 1 + k);
        out.push(Page {
            id: section_id(&c[1]),
            title: c[2].trim().to_string(),
            source: format!("{file}:{}", i + 1),
            body: lines[i + 1..end].join("\n").trim().to_string(),
            section: Some(c[1].to_string()),
            links: vec![],
        });
    }
}

/// A page per decision row: its topic, the RFC that decided it and the sections it changed.
fn decision_pages(entries: &[rows::Entry], out: &mut Vec<Page>) {
    for e in entries {
        let (title, source) = match TOPIC.captures(&e.topic) {
            Some(c) => (c[1].to_string(), c[2].to_string()),
            None => (e.topic.clone(), rows::REGISTRY.to_string()),
        };
        let sections = e
            .sections
            .iter()
            .map(|s| section_id(s))
            .collect::<Vec<_>>()
            .join(", ");
        for &id in &e.rows {
            out.push(Page {
                id: adr_id(id),
                title: title.clone(),
                source: source.clone(),
                body: format!("Decided in `{source}`. Sections: {sections}."),
                section: None,
                links: vec![],
            });
        }
    }
}

/// A page per area of `disputed_2000.toml`: who held it on 1 January 2000, who claimed it, the
/// situation, the source and the rule the model follows.
fn disputed_pages(text: &str, out: &mut Vec<Page>) -> Result<(), String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("{DISPUTED}: {e}"))?;
    let Some(toml::Value::Table(areas)) = doc.get("area") else {
        return Err(format!("{DISPUTED}: no [area] tables"));
    };
    for (id, v) in areas {
        let field = |k: &str| {
            v.get(k)
                .and_then(toml::Value::as_str)
                .ok_or(format!("{DISPUTED}: area {id}: {k} must be a string"))
        };
        let claimed: Vec<&str> = v
            .get("claimed_by")
            .and_then(toml::Value::as_array)
            .ok_or(format!("{DISPUTED}: area {id}: no claimed_by"))?
            .iter()
            .filter_map(toml::Value::as_str)
            .collect();
        let header = format!("[area.{id}]");
        let line = text
            .lines()
            .position(|l| l.trim() == header)
            .ok_or(format!("{DISPUTED}: no line {header}"))?;
        let claims = if claimed.is_empty() {
            String::new()
        } else {
            format!("**Claimed by:** {}\n\n", claimed.join(", "))
        };
        out.push(Page {
            id: format!("Disputed {id}"),
            title: field("name")?.to_owned(),
            source: format!("{DISPUTED}:{}", line + 1),
            body: format!(
                "**Held on 1 January 2000 by:** {}\n\n{claims}**Kind:** {}\n\n{}\n\n\
                 **Source:** Natural Earth admin-0 disputed areas 5.1.2, feature {id} (public \
                 domain), with the 2000 situation recorded in the pack's configuration.\n\n\
                 **In the model:** each area is assigned by 2000 de facto control as Natural \
                 Earth records it, except the overrides in `borders_2000.toml` (ADR 0006); the \
                 political map hatches this area and dashes its edge (ADR 0222).",
                field("held_by")?,
                field("kind")?,
                field("at_origin")?,
            ),
            section: None,
            links: vec![],
        });
    }
    Ok(())
}

/// Ids of the pages in `pages` that `text` names: ADR citations, register codes and `§`
/// sections. A mention with no page (a retired or provisional code) stays text.
fn links(text: &str, own: &str, pages: &BTreeMap<String, Page>) -> Vec<String> {
    let mut out: Vec<String> = rows::cites(text)
        .into_iter()
        .map(|(_, id)| adr_id(id))
        .chain(CODE.find_iter(text).map(|m| m.as_str().to_string()))
        .chain(
            text.split(|c: char| c == ',' || c.is_whitespace())
                .filter_map(|w| w.strip_prefix('§'))
                .map(|n| section_id(n.trim_end_matches('.'))),
        )
        .filter(|id| id != own && pages.contains_key(id))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn parse_terms(text: &str) -> Result<Vec<Term>, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("{TERMS}: {e}"))?;
    let Some(toml::Value::Array(raw)) = doc.get("term") else {
        return Err(format!("{TERMS}: no [[term]] tables"));
    };
    raw.iter()
        .enumerate()
        .map(|(i, v)| {
            let field = |k: &str| match v.get(k) {
                Some(toml::Value::String(s)) => Ok(s.clone()),
                _ => Err(format!("{TERMS}: term {}: {k} must be a string", i + 1)),
            };
            Ok(Term {
                name: field("name")?,
                page: field("page")?,
            })
        })
        .collect()
}

/// The pedia of the repository at `root`; errors on a term whose page does not exist and on
/// two pages with one id.
pub fn build(root: &Path) -> Result<Pedia, String> {
    let mut list = Vec::new();
    for file in rows::md_files(root, rows::SPEC_DIR) {
        let text = rows::read(root, &file)?;
        code_pages(&file, &text, &mut list);
        section_pages(&file, &text, &mut list);
    }
    let entries = rows::load(root)?;
    decision_pages(&entries, &mut list);
    disputed_pages(&rows::read(root, DISPUTED)?, &mut list)?;
    let mut deciders: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for e in &entries {
        for s in &e.sections {
            deciders
                .entry(s)
                .or_default()
                .extend(e.rows.iter().map(|&id| adr_id(id)));
        }
    }

    let mut pages = BTreeMap::new();
    for p in list {
        if let Some(first) = pages.insert(p.id.clone(), p) {
            let second = &pages[&first.id];
            return Err(format!(
                "page {} from {} and {}",
                first.id, first.source, second.source
            ));
        }
    }
    let linked: Vec<(String, Vec<String>)> = pages
        .values()
        .map(|p| {
            let mut l = links(&p.body, &p.id, &pages);
            if let Some(d) = p.section.as_deref().and_then(|s| deciders.get(s)) {
                l.extend(d.iter().cloned());
                l.sort();
                l.dedup();
            }
            (p.id.clone(), l)
        })
        .collect();
    for (id, l) in linked {
        pages.get_mut(&id).unwrap().links = l;
    }

    let terms = parse_terms(&rows::read(root, TERMS)?)?;
    let dangling: Vec<String> = terms
        .iter()
        .filter(|t| !pages.contains_key(&t.page))
        .map(|t| format!("term '{}' links to {}, which has no page", t.name, t.page))
        .collect();
    if !dangling.is_empty() {
        return Err(dangling.join("\n"));
    }
    Ok(Pedia { pages, terms })
}

/// The commit of the checkout, `+dirty` when the tree differs from it.
pub fn commit(root: &Path) -> Result<String, String> {
    let git = |args: &[&str]| {
        Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))
    };
    let head = git(&["rev-parse", "HEAD"])?;
    if !head.status.success() {
        return Err("git rev-parse HEAD failed".into());
    }
    let sha = String::from_utf8_lossy(&head.stdout).trim().to_string();
    let clean = git(&["diff", "--quiet", "HEAD"])?.status.success();
    Ok(if clean { sha } else { format!("{sha}+dirty") })
}

pub fn render(page: &Page, commit: &str) -> String {
    let mut out = format!("# {}: {}\n\n{}\n", page.id, page.title, page.body);
    if !page.links.is_empty() {
        let see = page
            .links
            .iter()
            .map(|id| format!("[{id}]({})", file_name(id)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("\nSee {see}.\n"));
    }
    out.push_str(&format!("\nSource: `{}` at {commit}\n", page.source));
    out
}

/// Whether `name` is one plain file name: no folder separator, no `.` or `..`, not absolute.
fn plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(parts.next(), Some(std::path::Component::Normal(n)) if n == name)
        && parts.next().is_none()
        && !name.contains(['/', '\\'])
}

/// Writes every page and `index.md`, the terms with their pages, to `out`. Every page's file
/// name is checked before anything is written; one that would leave `out` is an error.
pub fn write(pedia: &Pedia, out: &Path, commit: &str) -> Result<(), String> {
    if let Some(p) = pedia
        .pages
        .values()
        .find(|p| !plain_name(&file_name(&p.id)))
    {
        return Err(format!(
            "page `{}` ({}) is not a plain file name",
            p.id, p.source
        ));
    }
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let put = |name: &str, text: String| {
        let path = out.join(name);
        // A link left at a page's name is replaced, never written through.
        if fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            fs::remove_file(&path).map_err(|e| format!("{name}: {e}"))?;
        }
        fs::write(path, text).map_err(|e| format!("{name}: {e}"))
    };
    for p in pedia.pages.values() {
        put(&file_name(&p.id), render(p, commit))?;
    }
    let mut index = String::from("# Terms\n\n");
    for t in &pedia.terms {
        index.push_str(&format!("- [{}]({})\n", t.name, file_name(&t.page)));
    }
    index.push_str(&format!("\nSource: `{TERMS}` at {commit}\n"));
    put("index.md", index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str) -> (String, Page) {
        let p = Page {
            id: id.into(),
            title: String::new(),
            source: String::new(),
            body: String::new(),
            section: None,
            links: vec![],
        };
        (id.into(), p)
    }

    #[test]
    fn a_page_whose_file_name_leaves_the_folder_is_refused_before_any_write() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        for id in ["Disputed ../../x", "a/b", "/abs", "a\\b"] {
            let pedia = Pedia {
                pages: BTreeMap::from([page("ADR 0001"), page(id)]),
                terms: vec![],
            };
            assert!(write(&pedia, &out, "c").is_err(), "{id}");
            assert!(!out.exists(), "{id}");
        }
        let pedia = Pedia {
            pages: BTreeMap::from([page("ADR 0001"), page("§1.2")]),
            terms: vec![],
        };
        write(&pedia, &out, "c").unwrap();
        assert!(out.join("ADR-0001.md").exists() && out.join("s1.2.md").exists());
    }

    #[test]
    fn a_disputed_area_page_names_holder_claimants_and_rule() {
        let text = "[area.B01]\nname = \"Aksai Chin\"\nkind = \"claim\"\nheld_by = \"China\"\nclaimed_by = [\"India\"]\nat_origin = \"Held by China.\"\n";
        let mut out = vec![];
        disputed_pages(text, &mut out).unwrap();
        let p = &out[0];
        assert_eq!(
            (p.id.as_str(), p.title.as_str()),
            ("Disputed B01", "Aksai Chin")
        );
        assert!(p.source.ends_with(":1"));
        for want in ["China", "India", "Held by China.", "ADR 0006", "ADR 0222"] {
            assert!(p.body.contains(want), "{want}");
        }
    }

    #[test]
    fn every_disputed_area_has_a_page() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let pedia = build(&root).unwrap();
        let doc: toml::Table = rows::read(&root, DISPUTED).unwrap().parse().unwrap();
        for id in doc["area"].as_table().unwrap().keys() {
            assert!(pedia.pages.contains_key(&format!("Disputed {id}")), "{id}");
        }
    }

    #[test]
    fn known_mentions_link_and_unknown_ones_stay_text() {
        let pages: BTreeMap<_, _> = ["P03a", "ADR 0158", "ADR 0159", "§14.2"]
            .into_iter()
            .map(page)
            .collect();
        let text = "P03a and P60 (provisional), ADRs 0158 and 0159, ADR 9999; see §14.2, §99.";
        assert_eq!(
            links(text, "P03a", &pages),
            ["ADR 0158", "ADR 0159", "§14.2"]
        );
    }

    #[test]
    fn a_code_row_takes_its_table_headers() {
        let text =
            "| ID | Parameter | Class |\n| --- | --- | --- |\n| P01 | Theta | Literature |\n";
        let mut out = vec![];
        code_pages("spec/17.md", text, &mut out);
        assert_eq!(out[0].id, "P01");
        assert_eq!(out[0].title, "Theta");
        assert_eq!(out[0].source, "spec/17.md:3");
        assert_eq!(out[0].body, "**Parameter:** Theta\n\n**Class:** Literature");
    }

    #[test]
    fn a_code_sits_in_the_section_above_it() {
        let text =
            "## 17. Register\n\n### 17.1 Params\n\n| ID | Name |\n| --- | --- |\n| P01 | Theta |\n";
        let mut out = vec![];
        code_pages("spec/17.md", text, &mut out);
        assert_eq!(out[0].section.as_deref(), Some("17.1"));
    }

    #[test]
    fn a_section_ends_at_the_next_heading() {
        let text = "## 14. Engine\n\nIntro.\n\n### 14.2 Edits\n\nBody.\n\n#### Note\n\nNot in.\n";
        let mut out = vec![];
        section_pages("spec/14.md", text, &mut out);
        let ids: Vec<_> = out
            .iter()
            .map(|p| (p.id.as_str(), p.body.as_str()))
            .collect();
        assert_eq!(ids, [("§14", "Intro."), ("§14.2", "Body.")]);
        assert_eq!(out[1].source, "spec/14.md:5");
    }
}
