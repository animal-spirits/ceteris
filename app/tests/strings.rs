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
    let mut messages = ftl::messages(strings::EN).unwrap();
    messages.extend(ftl::messages(strings::EN_RUST).unwrap());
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

const SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

/// Modules whose literals are not window text, or are left to a later item of #844: diagnostics
/// shown inside a localized message (`{ $error }`), the command language and its edit log, key
/// chords, OS setting keys, profiler and GPU labels, the halt report filed on the issue
/// tracker, and the log file.
const NOT_UI: [&str; 18] = [
    "a11y.rs",
    "bench.rs",
    "branches.rs",
    "commands.rs",
    "fill.rs",
    "ftl.rs",
    "halt.rs",
    "log.rs",
    "map.rs",
    "ramps.rs",
    "session.rs",
    "settings.rs",
    "sim.rs",
    "strings.rs",
    "tokens.rs",
    "ui_tests.rs",
    "web.rs",
    "workbench.rs",
];

/// Literals in UI modules that are ids, not text, each with why.
const RUST_ALLOWED: [(&str, &str); 17] = [
    ("formats.rs", "en"),          // locale ids: the shipped locale
    ("formats.rs", "pseudo"),      // the pseudo-locale
    ("formats.rs", "en-001"),      // CLDR international English
    ("files.rs", "Ceteris"),       // the app's data folder
    ("files.rs", "autosave"),      // the autosave folder
    ("inspect.rs", "Disputed {}"), // a pedia page id
    ("lib.rs", "profile"),         // the profiling feature
    ("main.rs", "toml"),           // the scenario file extension
    ("main.rs", "en"),             // the default locale's id
    ("main.rs", "pack"),           // the pack folder beside the executable
    ("main.rs", "fixture"),        // the CETERIS_SETUP value that shows the setup fixture
    ("main.rs", "profile"),        // the CETERIS_BENCH value that profiles
    ("main.rs", "default"),        // the CETERIS_BENCH bench name
    ("main.rs", "web"),            // the pack's web folder
    ("main.rs", "load"),           // the halt kind of a world that did not load
    ("main.rs", "Space"),          // a key name in command chords
    ("setup.rs", "public domain"), // the setup fixture's licence data
];

/// The string literals of Rust `src` with their byte offsets, comments and char literals
/// skipped, raw strings included.
fn rust_literals(src: &str) -> Vec<(usize, String)> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = src[i..].find('\n').map_or(b.len(), |n| i + n);
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = src[i + 2..].find("*/").map_or(b.len(), |n| i + n + 4);
            }
            b'\'' => {
                i += if b.get(i + 1) == Some(&b'\\') {
                    src[i + 2..].find('\'').map_or(b.len(), |n| n + 3)
                } else if b.get(i + 2) == Some(&b'\'') {
                    3
                } else {
                    1
                };
            }
            b'r' if matches!(b.get(i + 1), Some(b'"' | b'#'))
                && (i == 0 || !b[i - 1].is_ascii_alphanumeric() && b[i - 1] != b'_') =>
            {
                let hashes = b[i + 1..].iter().take_while(|&&c| c == b'#').count();
                let start = i + 2 + hashes;
                let close = format!("\"{}", "#".repeat(hashes));
                let end = src[start..].find(&close).map_or(b.len(), |n| start + n);
                out.push((i, src[start..end].to_owned()));
                i = end + close.len();
            }
            b'"' => {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'"' {
                    j += if b[j] == b'\\' { 2 } else { 1 };
                }
                let text = src[i + 1..j.min(b.len())].to_owned();
                out.push((i, text));
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// Byte ranges of the calls in `src` whose literals are not text: `tr` (ids and variable
/// names), output to the terminal and the log, panics, assertions, profiler zones and
/// compile-time paths.
fn exempt_spans(src: &str) -> Vec<(usize, usize)> {
    const CALLS: [&str; 19] = [
        "tr(",
        "error!(",
        "warn!(",
        "info!(",
        "debug!(",
        "trace!(",
        "eprintln!(",
        "println!(",
        "panic!(",
        "unreachable!(",
        "assert!(",
        "assert_eq!(",
        "debug_assert!(",
        "zone!(",
        "include_str!(",
        "include!(",
        "env!(",
        "concat!(",
        ".expect(",
    ];
    let mut spans = Vec::new();
    for call in CALLS {
        for (at, _) in src.match_indices(call) {
            let word = call.chars().next().is_some_and(char::is_alphabetic);
            if word && src[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let open = at + call.len() - 1;
            let mut depth = 0;
            let mut in_str = false;
            let mut k = open;
            let b = src.as_bytes();
            while k < b.len() {
                match b[k] {
                    b'\\' if in_str => k += 1,
                    b'"' => in_str = !in_str,
                    b'(' if !in_str => depth += 1,
                    b')' if !in_str => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                k += 1;
            }
            spans.push((at, k));
        }
    }
    spans
}

/// Whether `text` reads as words: two ASCII letters in a row outside `{}` placeholders, and not
/// an environment variable, path, URL or file name.
fn reads_as_text(text: &str) -> bool {
    let mut bare = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    let letters = bare
        .as_bytes()
        .windows(2)
        .any(|w| w[0].is_ascii_alphabetic() && w[1].is_ascii_alphabetic());
    let env = !bare.is_empty()
        && bare
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    let file = bare.contains('/')
        || bare.rsplit_once('.').is_some_and(|(_, ext)| {
            !ext.is_empty()
                && ext.len() <= 7
                && ext
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
    letters && !env && !file
}

/// The user-facing literals of one Rust module outside its tests.
fn rust_findings(file: &str, src: &str) -> Vec<String> {
    let code = src.split("\n#[cfg(test)]").next().unwrap_or(src);
    let spans = exempt_spans(code);
    let ids = rust_ids();
    rust_literals(code)
        .into_iter()
        .filter(|(at, text)| {
            reads_as_text(text)
                && !ids.contains(text)
                && !spans.iter().any(|(a, b)| a <= at && at < b)
                && !RUST_ALLOWED.contains(&(file, text.as_str()))
        })
        .map(|(at, text)| {
            let line = code[..at].lines().count();
            format!("{file}:{line}: \"{text}\"")
        })
        .collect()
}

/// The message ids of `rust.ftl`; a literal equal to one is an id.
fn rust_ids() -> Vec<String> {
    ftl::messages(strings::EN_RUST)
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

fn rust_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = fs::read_dir(SRC)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "rs"))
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
fn rust_text_goes_through_the_strings_model() {
    let found: Vec<String> = rust_files()
        .iter()
        .filter(|(f, _)| !NOT_UI.contains(&f.as_str()))
        .flat_map(|(f, src)| rust_findings(f, src))
        .collect();
    let files = rust_files();
    for (file, text) in RUST_ALLOWED {
        let src = &files.iter().find(|(f, _)| f == file).unwrap().1;
        assert!(
            src.contains(&format!("\"{text}\"")),
            "stale allowance {file} {text}"
        );
    }
    assert!(
        found.is_empty(),
        "text the app builds in Rust belongs in locales/en/rust.ftl, through strings::tr \
         (ADR 0220):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_rust_lint_catches_text_and_spares_ids() {
    let flagged = |src: &str| rust_findings("x.rs", src).len();
    assert_eq!(flagged(r#"app.set_error("could not open".into());"#), 1);
    assert_eq!(flagged(r#"let s = "Wage";"#), 1);
    assert_eq!(flagged("let s = \"one \\\n two\";"), 1);
    assert_eq!(flagged(r##"let s = r#"Raw "text""#;"##), 1);
    assert_eq!(flagged(r#"tr("mode-wage", &[("tick", &t)])"#), 0);
    assert_eq!(flagged(r#"eprintln!("stale steady state");"#), 0);
    assert_eq!(flagged(r#"std::env::var("CETERIS_PACK")"#), 0);
    assert_eq!(flagged(r#"dir.join("web/provinces.fill")"#), 0);
    assert_eq!(flagged(r#"format!("{}: {e}", path)"#), 0);
    assert_eq!(flagged(r#"let q = '"'; // "a comment""#), 0);
    assert_eq!(
        flagged("fn f<'a>(x: &'a str) {}\n#[cfg(test)]\nmod t { \"Test text\" }"),
        0
    );
}

#[test]
fn every_rust_message_is_used_and_every_use_exists() {
    let code: String = rust_files()
        .into_iter()
        .map(|(_, s)| s)
        .collect::<Vec<_>>()
        .join("\n");
    let ids = rust_ids();
    let unused: Vec<&String> = ids
        .iter()
        .filter(|id| !code.contains(&format!("\"{id}\"")))
        .collect();
    assert!(unused.is_empty(), "unused messages in rust.ftl: {unused:?}");
    let missing: Vec<String> = code
        .match_indices("tr(\"")
        .filter(|(at, _)| !code[..*at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
        .map(|(at, _)| {
            let rest = &code[at + 4..];
            rest[..rest.find('"').unwrap()].to_owned()
        })
        .filter(|id| !ids.contains(id))
        .collect();
    assert!(missing.is_empty(), "tr ids without a message: {missing:?}");
}

#[test]
fn tr_follows_the_locale_on_every_thread() {
    assert_eq!(strings::tr("mode-wage", &[]), "Wage");
    strings::set_locale("pseudo").unwrap();
    let here = strings::tr("mode-wage", &[]);
    let worker = std::thread::spawn(|| strings::tr("mode-wage", &[]))
        .join()
        .unwrap();
    strings::set_locale("en").unwrap();
    assert_eq!((here.as_str(), worker.as_str()), ("Wágé~~", "Wágé~~"));
    assert!(strings::set_locale("xx").is_err());
    assert_eq!(strings::tr("no-such-message", &[]), "[no-such-message]");
}
