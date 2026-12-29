//! A disk cache of epsilon-fit trials. A trial is a deterministic function of the inputs, the
//! targets, the limits and epsilon, so a stored trial equals a recomputed one bit for bit: f64
//! values are stored as hex bit patterns. A run that dies or repeats (a resumed rented machine, a
//! report-only rerun) replays its cached trials and computes only the missing ones.
//!
//! The key covers the data, not the code: the caller keeps one cache directory per code revision
//! (`scripts/cloud/fit.sh` names it by the git tree hash).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::border::Fit;
use crate::epsilon::{Targets, Trial};
use crate::steady::Limits;
use ceteris_reference::io::Inputs;

/// Hashes what `Debug` writes without building the string.
struct HashWriter(Sha256);

impl std::fmt::Write for HashWriter {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.update(s.as_bytes());
        Ok(())
    }
}

fn bits(hasher: &mut Sha256, values: &[f64]) {
    hasher.update((values.len() as u64).to_le_bytes());
    for v in values {
        hasher.update(v.to_bits().to_le_bytes());
    }
}

pub struct TrialCache {
    dir: PathBuf,
    key: String,
}

impl TrialCache {
    /// The cache in `dir` for these inputs, targets and limits; `dir` is created on the first store.
    pub fn new(dir: &Path, inp: &Inputs, t: &Targets, limits: Limits) -> Self {
        let mut w = HashWriter(Sha256::new());
        write!(
            w,
            "d0-min{inp:?}{limits:?}{:?}{:?}{}",
            t.icio, t.theta_class, t.theta_fit
        )
        .expect("hashing cannot fail");
        let mut h = w.0;
        for v in [t.nu_target, t.ln_d, t.data_flows] {
            bits(&mut h, v);
        }
        let key = h
            .finalize()
            .iter()
            .take(16)
            .fold(String::new(), |mut s, b| {
                let _ = write!(s, "{b:02x}");
                s
            });
        Self {
            dir: dir.to_owned(),
            key,
        }
    }

    fn file(&self, epsilon: f64) -> PathBuf {
        self.dir
            .join(format!("{}-{:016x}.trial", self.key, epsilon.to_bits()))
    }

    /// `Some(None)` is a cached trial where no nu reaches the targets.
    pub fn load(&self, epsilon: f64) -> Option<Option<Trial>> {
        let text = std::fs::read_to_string(self.file(epsilon)).ok()?;
        decode(&text, epsilon)
    }

    pub fn store(&self, epsilon: f64, trial: &Option<Trial>) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let file = self.file(epsilon);
        let part = file.with_extension("part");
        std::fs::write(&part, encode(trial)).map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, &file).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// The steps an earlier run stored of the class fit from `trial`.
    pub(crate) fn steps(&self, trial: &Trial) -> Steps {
        let hash = Sha256::digest(encode(&Some(trial.clone())));
        let of_trial: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
        let file = self
            .file(trial.epsilon)
            .with_extension(format!("{of_trial}.steps"));
        Steps {
            done: std::fs::read_to_string(&file)
                .map(|t| read_steps(&t))
                .unwrap_or_default(),
            file: Some(file),
            taken: 0,
        }
    }
}

/// The finished steps of the class fit from one trial (`epsilon::fit_class_scales`), in the order
/// it takes them (RFC 0688). The class fit is a deterministic function of the trial and of what the
/// cache's key covers, so a fit started again takes the same steps and replays the stored ones.
/// One line per step: its number, its values, and a full stop that a line cut short lacks.
#[derive(Default)]
pub struct Steps {
    file: Option<PathBuf>,
    done: BTreeMap<usize, Vec<f64>>,
    taken: usize,
}

impl Steps {
    /// The next step's values, if an earlier run stored them.
    pub(crate) fn next(&mut self) -> Option<Vec<f64>> {
        self.taken += 1;
        self.done.remove(&self.taken)
    }

    /// Stores the values of the step last asked for.
    pub(crate) fn store(&self, values: &[f64]) -> Result<(), String> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let failed = |e: std::io::Error| format!("{}: {e}", file.display());
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)
            .map_err(failed)?;
        // a line cut short must not take this one with it
        writeln!(f, "\n{} {} .", self.taken, floats(values)).map_err(failed)
    }
}

/// The steps in `text`, an incomplete line left out.
fn read_steps(text: &str) -> BTreeMap<usize, Vec<f64>> {
    text.lines()
        .filter_map(|l| {
            let (n, values) = l.strip_suffix(" .")?.split_once(' ')?;
            let values = values
                .split_whitespace()
                .map(|h| u64::from_str_radix(h, 16).ok().map(f64::from_bits))
                .collect::<Option<Vec<_>>>()?;
            (!values.is_empty()).then_some((n.parse().ok()?, values))
        })
        .collect()
}

/// A border fit as the values of one step.
pub(crate) fn fit_values(fit: &Fit) -> Vec<f64> {
    let clamped = fit.clamped.iter().map(|&c| f64::from(u8::from(c)));
    [fit.evaluations as f64]
        .into_iter()
        .chain(fit.nu.iter().copied())
        .chain(fit.share.iter().copied())
        .chain(clamped)
        .collect()
}

/// The border fit of `groups` to `target` that [`fit_values`] gave.
pub(crate) fn fit_of(values: &[f64], groups: &[Vec<usize>], target: &[f64]) -> Option<Fit> {
    let (&evaluations, rest) = values.split_first()?;
    let n = groups.len();
    (rest.len() == 3 * n).then(|| Fit {
        groups: groups.to_vec(),
        nu: rest[..n].to_vec(),
        target: target.to_vec(),
        share: rest[n..2 * n].to_vec(),
        evaluations: evaluations as usize,
        clamped: rest[2 * n..].iter().map(|&c| c != 0.0).collect(),
    })
}

fn floats(values: &[f64]) -> String {
    values
        .iter()
        .map(|v| format!("{:016x}", v.to_bits()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn ints<'a>(values: impl IntoIterator<Item = &'a usize>) -> String {
    values
        .into_iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

fn encode(trial: &Option<Trial>) -> String {
    let Some(t) = trial else {
        return "none\n".into();
    };
    let f = &t.fit;
    let groups = f.groups.iter().map(ints).collect::<Vec<_>>().join(",");
    let clamped: Vec<usize> = f.clamped.iter().map(|&c| usize::from(c)).collect();
    format!(
        "trial\ngroups {groups}\nnu {}\ntarget {}\nshare {}\nevaluations {}\nclamped {}\n\
         ln_d0 {}\nscale {}\npooled {}\nclasses {}\ntheta2 {}\ntheta_surrogates {}\n",
        floats(&f.nu),
        floats(&f.target),
        floats(&f.share),
        f.evaluations,
        ints(&clamped),
        floats(&t.ln_d0),
        floats(&t.scale),
        floats(&[t.pooled]),
        floats(&t.classes),
        floats(&[t.theta2]),
        t.theta_surrogates
            .iter()
            .map(|s| format!("{};", floats(s)))
            .collect::<String>(),
    )
}

fn decode(text: &str, epsilon: f64) -> Option<Option<Trial>> {
    let mut lines = text.lines();
    match lines.next()? {
        "none" => return Some(None),
        "trial" => {}
        _ => return None,
    }
    let mut field =
        |name: &str| -> Option<&str> { lines.next()?.strip_prefix(name).map(str::trim) };
    let parse_f = |s: &str| -> Option<Vec<f64>> {
        s.split_whitespace()
            .map(|h| u64::from_str_radix(h, 16).ok().map(f64::from_bits))
            .collect()
    };
    let parse_u =
        |s: &str| -> Option<Vec<usize>> { s.split_whitespace().map(|v| v.parse().ok()).collect() };
    let groups = field("groups")?
        .split(',')
        .map(parse_u)
        .collect::<Option<Vec<_>>>()?;
    let nu = parse_f(field("nu")?)?;
    let target = parse_f(field("target")?)?;
    let share = parse_f(field("share")?)?;
    let evaluations = field("evaluations")?.parse().ok()?;
    let clamped = parse_u(field("clamped")?)?
        .into_iter()
        .map(|c| c != 0)
        .collect();
    let ln_d0 = parse_f(field("ln_d0")?)?;
    let scale = parse_f(field("scale")?)?;
    let pooled = *parse_f(field("pooled")?)?.first()?;
    let classes = parse_f(field("classes")?)?;
    let theta2 = *parse_f(field("theta2")?)?.first()?;
    // a file from before #1498 has no surrogate line: a miss, recomputed
    let theta_surrogates = field("theta_surrogates")?
        .split_terminator(';')
        .map(parse_f)
        .collect::<Option<Vec<_>>>()?;
    Some(Some(Trial {
        epsilon,
        theta2,
        fit: Fit {
            groups,
            nu,
            target,
            share,
            evaluations,
            clamped,
        },
        ln_d0,
        scale,
        pooled,
        classes,
        theta_surrogates,
    }))
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, Steps, read_steps};

    /// Steps come back in the order they were taken, one that was not stored is missing, and a
    /// line cut short is left out without harm to the next.
    #[test]
    fn stored_steps_are_replayed_and_a_cut_line_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a").join("x.steps");
        let steps = |done| Steps {
            file: Some(file.clone()),
            done,
            taken: 0,
        };
        let mut s = steps(BTreeMap::new());
        assert_eq!(s.next(), None);
        s.store(&[0.1, f64::NAN]).unwrap();
        assert_eq!(s.next(), None); // not stored
        assert_eq!(s.next(), None);
        s.store(&[-3.0]).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        let mut s = steps(read_steps(&text));
        let first = s.next().unwrap();
        assert!(first[0] == 0.1 && first[1].is_nan(), "{first:?}");
        assert_eq!((s.next(), s.next()), (None, Some(vec![-3.0])));

        std::fs::write(&file, &text[..text.len() - 6]).unwrap();
        let mut s = steps(read_steps(&std::fs::read_to_string(&file).unwrap()));
        assert!(s.next().is_some() && s.next().is_none() && s.next().is_none());
        s.store(&[-3.0]).unwrap();
        let mut s = steps(read_steps(&std::fs::read_to_string(&file).unwrap()));
        assert!(s.next().is_some() && s.next().is_none());
        assert_eq!(s.next(), Some(vec![-3.0]));
    }
}
