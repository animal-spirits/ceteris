use std::fmt::Write;
use std::path::Path;

fn main() {
    // Element names and types for the UI tree tests (`src/ui_tests.rs`), in debug builds only.
    let debug = std::env::var("PROFILE").is_ok_and(|p| p == "debug");
    let config = slint_build::CompilerConfiguration::new().with_debug_info(debug);
    slint_build::compile_with_config("ui/app.slint", config).expect("compiling ui/app.slint");
    pedia();
}

/// The pedia pages (ADR 0158) as static tables in `OUT_DIR/pedia.rs`; a dangling term link
/// fails the build.
fn pedia() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for dep in ["spec", "docs/pedia/terms.toml"] {
        println!("cargo:rerun-if-changed=../{dep}");
    }
    let pedia = ceteris_pedia::build(&root).unwrap_or_else(|e| panic!("pedia: {e}"));
    let commit = ceteris_pedia::commit(&root).unwrap_or_else(|e| panic!("pedia: {e}"));
    let mut out = format!("pub const COMMIT: &str = {commit:?};\npub static PAGES: &[Page] = &[\n");
    for p in pedia.pages.values() {
        writeln!(
            out,
            "    Page {{ id: {:?}, title: {:?}, source: {:?}, body: {:?}, links: &{:?} }},",
            p.id, p.title, p.source, p.body, p.links
        )
        .unwrap();
    }
    out.push_str("];\npub static TERMS: &[(&str, &str)] = &[\n");
    for t in &pedia.terms {
        writeln!(out, "    ({:?}, {:?}),", t.name, t.page).unwrap();
    }
    out.push_str("];\n");
    let dir = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&dir).join("pedia.rs"), out).unwrap();
}
