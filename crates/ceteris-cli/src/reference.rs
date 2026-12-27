//! `ceteris reference`: the independent reference model's solve.

use super::*;

/// `reference solve --inputs DIR --out DIR [--from DIR]`: exit 1 without an equilibrium. With
/// `--from`, the solve continues from that export's equilibrium to `--inputs`, which must differ
/// from it only in its crossings, productivity or wage floors (ADRs 0565, 0922).
pub(crate) fn reference(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    if args.next().as_deref() != Some("solve") {
        return Err("expected a reference command, solve".into());
    }
    let (mut inputs, mut out, mut from) = (None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--inputs" => {
                inputs = Some(PathBuf::from(
                    args.next().ok_or("--inputs needs a directory")?,
                ))
            }
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a directory")?)),
            "--from" => {
                from = Some(PathBuf::from(
                    args.next().ok_or("--from needs a directory")?,
                ))
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let inputs = inputs.ok_or("--inputs is required")?;
    let out = out.ok_or("--out is required")?;
    let inp = reference_io::load(&inputs)?;
    let solved = match from {
        Some(from) => {
            let from = reference_io::load(&from)?;
            let first = continuation::FIRST_STEP;
            continuation::equilibrium(&from, &inp, None, first, solve::TOL, None, &mut |l| {
                eprintln!("{l}")
            })
        }
        None => solve::equilibrium(&Model::new(&inp)?, None, solve::TOL, None),
    };
    let eq = match solved {
        Ok(eq) => eq,
        Err(e) => {
            eprintln!("no equilibrium: {e}");
            return Ok(ExitCode::FAILURE);
        }
    };
    output::write(&out, &inp, &eq)?;
    println!(
        "{}",
        output::json_object(&output::info_json(&eq.info, true))
    );
    Ok(ExitCode::SUCCESS)
}
