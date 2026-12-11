//! The documentation book of ADR 0219 (`docs/book/`): every page in `SUMMARY.md` exists, every
//! page is in it, and every link resolves, to a page of the book or, through its GitHub address,
//! to a file of the repository.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

pub const BOOK_SRC: &str = "docs/book/src";
pub const SUMMARY: &str = "SUMMARY.md";
/// Repository files are linked by their address on main, so the links work in the built book.
pub const REPO_URL: &str = "https://github.com/animal-spirits/ceteris/";

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\(([^)\s]+)\)").unwrap());

/// Link targets outside fenced code blocks, with their line numbers.
pub fn links(text: &str) -> Vec<(usize, String)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.extend(LINK.captures_iter(line).map(|c| (i + 1, c[1].to_string())));
        }
    }
    out
}

/// Joins `target` to the directory of `page` (both relative to the book's source), or `None`
/// when it leaves the source.
fn resolve(page: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = page.split('/').collect();
    parts.pop();
    for c in target.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            c => parts.push(c),
        }
    }
    Some(parts.join("/"))
}

/// The book's errors. `pages` are (path relative to the source, text), `SUMMARY.md` among them;
/// `in_repo` says whether a repository path exists.
pub fn check(pages: &[(String, String)], in_repo: impl Fn(&str) -> bool) -> Vec<String> {
    let mut errors = Vec::new();
    let Some((_, summary)) = pages.iter().find(|(p, _)| p == SUMMARY) else {
        return vec![format!("{BOOK_SRC}/{SUMMARY} is missing")];
    };
    let is_page = |p: &str| pages.iter().any(|(q, _)| q == p);
    let listed: Vec<String> = links(summary).into_iter().map(|(_, t)| t).collect();
    for (p, _) in pages {
        if p != SUMMARY && !listed.contains(p) {
            errors.push(format!("{BOOK_SRC}/{p} is not in {SUMMARY}"));
        }
    }
    for (page, text) in pages {
        for (line, target) in links(text) {
            let at = format!("{BOOK_SRC}/{page}:{line}");
            let path = target.split('#').next().unwrap_or("");
            if let Some(rest) = path.strip_prefix(REPO_URL) {
                let file = rest
                    .strip_prefix("blob/main/")
                    .or_else(|| rest.strip_prefix("tree/main/"));
                match file {
                    Some(f) if in_repo(f.trim_end_matches('/')) => {}
                    Some(f) => errors.push(format!("{at}: {f} is not in the repository")),
                    None => errors.push(format!(
                        "{at}: link a repository file as {REPO_URL}blob/main/PATH"
                    )),
                }
            } else if path.is_empty() || target.contains(':') {
                // An anchor on the page, or a site outside the repository.
            } else {
                match resolve(page, path) {
                    Some(p) if is_page(&p) => {}
                    Some(p) => errors.push(format!("{at}: {p} is not a page of the book")),
                    None => errors.push(format!(
                        "{at}: {target} leaves the book; link repository files by address"
                    )),
                }
            }
        }
    }
    errors
}

fn pages_under(root: &Path, rel: &str, out: &mut Vec<(String, String)>) -> Result<(), String> {
    let dir = root.join(BOOK_SRC).join(rel);
    let mut items: Vec<_> = fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| (e.path(), e.file_type()))
        .collect();
    items.sort_by(|a, b| a.0.cmp(&b.0));
    for (p, kind) in items {
        let kind = kind.map_err(|e| format!("{}: {e}", p.display()))?;
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let path = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        // A link is not followed: links to folders could make the walk read a folder many times.
        if kind.is_symlink() && p.is_dir() {
            return Err(format!(
                "{}: a link to a folder in the book is not followed; move the pages in",
                p.display()
            ));
        }
        if kind.is_dir() {
            pages_under(root, &path, out)?;
        } else if name.ends_with(".md") {
            let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            out.push((path, text));
        }
    }
    Ok(())
}

pub fn check_repo(root: &Path) -> Result<Vec<String>, String> {
    let mut pages = Vec::new();
    pages_under(root, "", &mut pages)?;
    Ok(check(&pages, |f| root.join(f).exists()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(pages: &[(&str, &str)]) -> Vec<(String, String)> {
        pages
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect()
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_in_the_book_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let src = root.path().join(BOOK_SRC);
        fs::create_dir_all(src.join("dev")).unwrap();
        fs::write(src.join("dev/page.md"), "x").unwrap();
        std::os::unix::fs::symlink(src.join("dev"), src.join("again")).unwrap();
        let mut pages = Vec::new();
        let e = pages_under(root.path(), "", &mut pages).unwrap_err();
        assert!(e.contains("not followed"), "{e}");
    }

    #[test]
    fn a_consistent_book_passes() {
        let pages = book(&[
            ("SUMMARY.md", "- [Intro](intro.md)\n- [Build](dev/build.md)"),
            (
                "intro.md",
                "See [build](dev/build.md#tests) and [the web](https://example.org).",
            ),
            (
                "dev/build.md",
                "[Intro](../intro.md), [rules](https://github.com/animal-spirits/ceteris/blob/main/CLAUDE.md), [here](#top)\n```\nx[0](y)\n```",
            ),
        ]);
        assert_eq!(check(&pages, |f| f == "CLAUDE.md"), Vec::<String>::new());
    }

    #[test]
    fn missing_pages_orphans_and_broken_links_are_named() {
        let pages = book(&[
            ("SUMMARY.md", "- [Intro](intro.md)\n- [Gone](gone.md)"),
            (
                "intro.md",
                "[a](nope.md) [b](../../CLAUDE.md) [c](https://github.com/animal-spirits/ceteris/blob/main/missing.md) [d](https://github.com/animal-spirits/ceteris/issues/1)",
            ),
            ("orphan.md", ""),
        ]);
        let errors = check(&pages, |_| false);
        let expect = [
            "orphan.md is not in SUMMARY.md",
            "SUMMARY.md:2: gone.md is not a page of the book",
            "intro.md:1: nope.md is not a page of the book",
            "intro.md:1: ../../CLAUDE.md leaves the book",
            "intro.md:1: missing.md is not in the repository",
            "intro.md:1: link a repository file as",
        ];
        assert_eq!(errors.len(), expect.len(), "{errors:#?}");
        for (e, x) in errors.iter().zip(expect) {
            assert!(e.contains(x), "{e} should contain {x}");
        }
    }
}
