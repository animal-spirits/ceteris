use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: pedia --out DIR";

fn run(args: &[String]) -> Result<(), String> {
    let out = match args {
        [flag, dir] if flag == "--out" => PathBuf::from(dir),
        _ => return Err(USAGE.into()),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pedia = ceteris_pedia::build(&root)?;
    ceteris_pedia::write(&pedia, &out, &ceteris_pedia::commit(&root)?)?;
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
