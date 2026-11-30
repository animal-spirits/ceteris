//! ADR 0220: Slint markup holds no user-facing literal, every message is used, and every shipped
//! locale formats every message.

use std::fs;
use std::path::Path;

use ceteris_app::{ftl, strings};

const UI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/ui");

/// Literals that are not user-facing text: font family names.
const ALLOWED: [(&str, &str); 3] = [
    ("tokens.slint", "IBM Plex Sans Condensed"),
    ("tokens.slint", "Source Serif 4"),
    ("tokens.slint", "IBM Plex Mono"),
];

/// The string literals of one line of Slint, comments dropped.
fn literals(line: &str) -> Vec<(usize, &str)> {
    let code = line.split("//").next().unwrap_or("");
    let mut out = Vec::new();
    let mut rest = code;
    let mut offset = 0;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(len) = after.find('"') else { break };
        out.push((offset + start, &after[..len]));
        offset += start + len + 2;
        rest = &after[len + 1..];
    }
    out
}

/// Whether a literal at `at` in `line` is not user-facing: empty, a path, a pedia term key, or a
/// command id passed to `root.command`.
fn exempt(file: &str, line: &str, at: usize, text: &str) -> bool {
    let before = line[..at].trim_end();
    text.is_empty()
        || before.ends_with("@image-url(")
        || line.trim_start().starts_with("import ")
        || before.ends_with("term:")
        || (before.ends_with("root.command(") && command_id(text))
        || ALLOWED.contains(&(file, text))
}

/// A command id such as `time.seek `: lower-case words joined by dots.
fn command_id(text: &str) -> bool {
    text.contains('.')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-. ".contains(c))
}

fn slint_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = fs::read_dir(UI)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "slint"))
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read_to_string(e.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

#[test]
fn slint_markup_has_no_user_facing_literal() {
    let mut found = Vec::new();
    for (file, src) in slint_files() {
        for (n, line) in src.lines().enumerate() {
            for (at, text) in literals(line) {
                if !exempt(&file, line, at, text) {
                    found.push(format!("{file}:{}: \"{text}\"", n + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "user-facing text belongs in locales/en/app.ftl (ADR 0220):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_lint_catches_text_and_spares_ids() {
    let flagged = |line: &str| {
        literals(line)
            .into_iter()
            .filter(|(at, t)| !exempt("app.slint", line, *at, t))
            .count()
    };
    assert_eq!(flagged(r#"text: "Close";"#), 1);
    assert_eq!(flagged(r#"title: "UI scale " + scale + "%";"#), 2);
    assert_eq!(flagged(r#"text: Strings.close; // "Close""#), 0);
    assert_eq!(
        flagged(r#"clicked => { root.command("time.seek " + field.text); }"#),
        0
    );
    assert_eq!(flagged(r#"clicked => { root.command("Seek now"); }"#), 1);
    assert_eq!(flagged(r#"term: "Fork";"#), 0);
    assert_eq!(flagged(r#"source: @image-url("../a.svg");"#), 0);
    assert_eq!(flagged(r#"if root.note != "": Text {"#), 0);
}

#[test]
fn every_message_is_used_in_the_markup() {
    let markup: String = slint_files().into_iter().map(|(_, s)| s).collect();
    let unused: Vec<String> = ftl::messages(strings::EN)
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| {
            !markup.contains(&format!("Strings.{id};"))
                && !markup.contains(&format!("Strings.{id} "))
                && !markup.contains(&format!("Strings.{id},"))
                && !markup.contains(&format!("Strings.{id}]"))
                && !markup.contains(&format!("Strings.{id}("))
        })
        .collect();
    assert!(unused.is_empty(), "unused messages: {unused:?}");
}

#[test]
fn every_locale_formats_every_message() {
    let messages = ftl::messages(strings::EN).unwrap();
    assert!(messages.len() > 50);
    for locale in strings::LOCALES {
        let bundle = strings::Bundle::new(locale).unwrap();
        for (id, vars) in &messages {
            let args: Vec<(&str, &str)> = vars.iter().map(|v| (v.as_str(), "x")).collect();
            let text = bundle
                .format(id, &args)
                .unwrap_or_else(|e| panic!("{locale}: {e}"));
            assert!(!text.trim().is_empty(), "{locale} {id}");
        }
    }
}

#[test]
fn variables_are_read_in_order_of_use() {
    let m = ftl::messages("a = x\nb = { $first }, { $second } and { $first }\n").unwrap();
    assert_eq!(m[0], ("a".into(), vec![]));
    assert_eq!(m[1], ("b".into(), vec!["first".into(), "second".into()]));
    assert!(ftl::messages("-term = x\n").is_err());
    assert!(ftl::messages("a =\n    .attr = x\n").is_err());
    assert!(Path::new(UI).join("app.slint").is_file());
}
