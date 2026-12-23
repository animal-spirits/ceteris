//! Where the reference's continuation stops on the full pack (#1702, temporary): the baselines to
//! month 204, each root kept in `P3_ROOTS` so a later run starts from it.

#[path = "../../ceteris-calibrate/tests/common/data.rs"]
mod data;

use ceteris_calibrate::benchmark;
use ceteris_compare::comparison::Experiment;
use ceteris_econ::EconParams;
use ceteris_econ::systems::drift_factors;

#[test]
#[ignore = "needs the full pack"]
fn where_the_reference_stops() {
    let Some(dir) = data::dir("CETERIS_PACK", "pack") else {
        return;
    };
    let world = benchmark::world(&dir, &[], None).unwrap();
    let inputs = world.inputs();
    let roots = std::path::PathBuf::from(std::env::var("P3_ROOTS").unwrap());
    std::fs::create_dir_all(&roots).unwrap();
    let work = roots.join("exports");
    let mut experiment = Experiment::new(&work, &dir, &inputs.wedges.tariff).unwrap();
    let codes = benchmark::codes(&dir).unwrap();
    let drift = |month| drift_factors(inputs, &EconParams::default(), month);
    let at = drift(204);
    let show = |c: usize| {
        let [a, phi] = at[c];
        format!(
            "{c} {} alpha {:.4} phi {phi:.4e} s_L {:.3} provinces {}",
            codes[c],
            a / phi,
            inputs.countries.s_l[c],
            experiment
                .baseline
                .province_country
                .iter()
                .filter(|&&k| k == c)
                .count()
        )
    };
    eprintln!("C at month 204: {}", show(105.min(codes.len() - 1)));
    for (what, key) in [
        ("phi", (|[_, p]: [f64; 2]| p) as fn([f64; 2]) -> f64),
        ("alpha", |[a, p]| a / p),
    ] {
        let mut order: Vec<usize> = (0..codes.len()).collect();
        order.sort_by(|&a, &b| key(at[a]).total_cmp(&key(at[b])));
        for &c in order.iter().take(6).chain(order.iter().rev().take(6)) {
            eprintln!("C {what}: {}", show(c));
        }
    }
    for month in [48, 84, 144, 204] {
        let start = std::time::Instant::now();
        let file = roots.join(format!("{month}.f64"));
        let kept = std::fs::read(&file).ok().map(|b| {
            b.chunks_exact(8)
                .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
                .collect()
        });
        match experiment.baseline_at(&drift(month), kept) {
            Ok(x) => {
                let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(&file, bytes).unwrap();
                eprintln!(
                    "C month {month} solved, {:.0} s",
                    start.elapsed().as_secs_f64()
                );
            }
            Err(e) => {
                eprintln!(
                    "C month {month}: {e}, {:.0} s",
                    start.elapsed().as_secs_f64()
                );
                // the same month straight from the calibration: another path to the root
                let start = std::time::Instant::now();
                let mut direct = Experiment::new(&work, &dir, &inputs.wedges.tariff).unwrap();
                let end = direct.baseline_at(&drift(month), None);
                eprintln!(
                    "C month {month} from the calibration: {}, {:.0} s",
                    end.map_or_else(|e| e, |_| "solved".into()),
                    start.elapsed().as_secs_f64()
                );
                break;
            }
        }
    }
}
