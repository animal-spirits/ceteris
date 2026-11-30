use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: pedia --out DIR";

/// The commit of the checkout, `+dirty` when the tree has changes (P3 controller ruling on
/// engine versions).
fn commit(root: &Path) -> Result<String, String> {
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

fn run(args: &[String]) -> Result<(), String> {
    let out = match args {
        [flag, dir] if flag == "--out" => PathBuf::from(dir),
        _ => return Err(USAGE.into()),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pedia = ceteris_pedia::build(&root)?;
    ceteris_pedia::write(&pedia, &out, &commit(&root)?)?;
    println!(
        "pedia: {} pages, {} terms, in {}",
        pedia.pages.len(),
        pedia.terms.len(),
        out.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
