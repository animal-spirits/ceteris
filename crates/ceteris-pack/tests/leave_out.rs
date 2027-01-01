//! Leave-one-out check of the IO imputation on hand-made ICIO economies.

use std::collections::BTreeMap;

use ceteris_pack::econ::goods::TEN;
use ceteris_pack::econ::icio::{Rules, impute};
use ceteris_pack::econ::leave_out::{
    HeldOut, METRICS, errors, leave_one_out, sign_test, terciles, verdicts,
};
use ceteris_pack::read::baci::Trade;
use ceteris_pack::read::icio::{CountryIo, HOUSEHOLDS_ONLY, Wdi};
use ceteris_pack::read::people::Observed;
use ceteris_pack::read::wdi::Names;

/// The goods of the fixtures, those of P2.
const N_GOODS: usize = 10;

const VA: [f64; N_GOODS] = [10.0, 4.0, 1.0, 6.0, 2.0, 1.0, 1.0, 3.0, 2.0, 70.0];

/// Every coefficient `a`, so each input column takes 10 a of output.
fn economy(a: f64) -> CountryIo {
    CountryIo {
        output: VA.map(|v| v / (1.0 - 10.0 * a)).to_vec(),
        va: VA.to_vec(),
        io: vec![vec![a; N_GOODS]; N_GOODS],
        final_demand_shares: vec![0.1; N_GOODS],
        final_demand_split: vec![HOUSEHOLDS_ONLY; N_GOODS],
        coal_share: 0.0,
        extraction: vec![0.0; N_GOODS],
        extraction_output: 0.0,
        phi: vec![vec![1.0; N_GOODS]; N_GOODS],
        extraction_flow: vec![0.0; N_GOODS],
        extraction_rated: vec![0.0; N_GOODS],
    }
}

fn map<T: Clone>(v: &[(&str, T)]) -> BTreeMap<String, T> {
    v.iter()
        .map(|(k, x)| ((*k).to_owned(), x.clone()))
        .collect()
}

#[test]
fn errors_are_zero_on_the_truth_and_known_on_a_doubled_table() {
    let truth = economy(0.01);
    assert_eq!(errors(&truth, &truth, None)[..3], [0.0; 3]);
    let got = economy(0.02);
    let [coef, mult, va, open] = errors(&truth, &got, None);
    // Every coefficient doubles; multipliers 1 / (1 - 10 a): 1 / 0.8 against 1 / 0.9.
    assert!((coef - 1.0).abs() < 1e-12);
    assert!((mult - 0.125).abs() < 1e-12);
    assert_eq!(va, 0.0);
    assert!(open.is_nan());
}

#[test]
fn openness_compares_import_shares_at_the_two_outputs() {
    let truth = economy(0.0);
    let mut got = truth.clone();
    got.output = truth.output.iter().map(|x| 2.0 * x).collect();
    let t = Trade {
        exports: vec![0.0; N_GOODS],
        imports: vec![100e6 / N_GOODS as f64; N_GOODS],
    };
    // X = 100, M = 100: 1/2; X = 200: 1/3.
    let open = errors(&truth, &got, Some(&t))[3];
    assert!((open - (0.5 - 1.0 / 3.0)).abs() < 1e-12);
}

struct World {
    icio: BTreeMap<String, CountryIo>,
    wdi: Wdi,
    obs: Observed,
}

/// AAA and BBB in R1 with close technologies and incomes; CCC in R2, far from both.
fn world() -> World {
    let codes = ["AAA", "BBB", "CCC"];
    World {
        icio: map(&[
            ("AAA", economy(0.02)),
            ("BBB", economy(0.025)),
            ("CCC", economy(0.06)),
        ]),
        wdi: Wdi {
            gdp: map(&codes.map(|c| (c, 100e6))),
            income: map(&[("AAA", 10000.0), ("BBB", 12000.0), ("CCC", 2000.0)]),
            ..Wdi::default()
        },
        obs: Observed {
            region: map(&[
                ("AAA", "R1".to_owned()),
                ("BBB", "R1".into()),
                ("CCC", "R2".into()),
            ]),
            gdp_per_capita: map(&[("AAA", 10000.0), ("BBB", 12000.0), ("CCC", 2000.0)]),
            population: map(&codes.map(|c| (c, 1e4))),
            ..Observed::default()
        },
    }
}

fn run(w: &World) -> Vec<HeldOut> {
    let parts = |c: &str| vec![c.to_owned()];
    let rules = Rules {
        parts: &parts,
        inside: &[],
        regions: &[],
    };
    let countries: Vec<(String, String)> = ["AAA", "BBB", "CCC", "ZZZ"]
        .map(|c| (c.to_owned(), c.to_owned()))
        .to_vec();
    leave_one_out(
        &TEN,
        &countries,
        &w.icio,
        &w.wdi,
        &w.obs,
        &Names::new(),
        &BTreeMap::new(),
        &rules,
    )
    .unwrap()
}

#[test]
fn each_icio_economy_is_imputed_from_the_others_by_the_production_procedure() {
    let w = world();
    let rows = run(&w);
    let held: Vec<&str> = rows.iter().map(|r| r.code.as_str()).collect();
    assert_eq!(held, ["AAA", "BBB", "CCC"]);
    let aaa = &rows[0];
    assert_eq!(aaa.donor, "BBB");
    assert_eq!(aaa.donors, 2);
    // The same table `impute` gives with AAA left out.
    let parts = |c: &str| vec![c.to_owned()];
    let rules = Rules {
        parts: &parts,
        inside: &[],
        regions: &[],
    };
    let mut without = w.icio.clone();
    without.remove("AAA");
    let e = impute(
        &TEN,
        &[("AAA".into(), "AAA".into())],
        &without,
        &w.wdi,
        &w.obs,
        &Names::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &rules,
    )
    .unwrap();
    let direct = errors(&w.icio["AAA"], &e["AAA"].table, None);
    assert_eq!(aaa.imputed[..3], direct[..3]);
    assert!(aaa.imputed[3].is_nan());
    // The in-region donor beats the mean over BBB and CCC on the coefficients.
    assert!(aaa.imputed[0] < aaa.any_donor[0]);
    assert!(aaa.any_donor[3].is_nan());
}

#[test]
fn the_pass_rule_is_a_one_sided_sign_test_against_the_any_donor_mean() {
    assert!((sign_test(10, 10) - 0.5f64.powi(10)).abs() < 1e-15);
    assert!((sign_test(0, 7) - 1.0).abs() < 1e-12);
    // P(Bin(20, 1/2) >= 15) = 0.020695.
    assert!((sign_test(15, 20) - 0.020_694_732_666).abs() < 1e-9);
    let row = |i: usize, a: f64, b: f64| HeldOut {
        code: format!("C{i:02}"),
        donor: String::new(),
        income: Some(i as f64),
        imputed: [a, a, b, f64::NAN],
        any_donor: [b, b, b, 1.0],
        donors: 1,
    };
    let rows: Vec<HeldOut> = (0..20)
        .map(|i| {
            if i < 15 {
                row(i, 1.0, 2.0)
            } else {
                row(i, 3.0, 2.0)
            }
        })
        .collect();
    let v = verdicts(&rows);
    assert_eq!(v.iter().map(|v| v.metric).collect::<Vec<_>>(), METRICS);
    assert_eq!((v[0].wins, v[0].n), (15, 20));
    assert!(v[0].pass);
    // All ties: nothing decided, no pass.
    assert_eq!((v[2].wins, v[2].n, v[2].pass), (0, 0, false));
    assert_eq!(v[3].n, 0);
    assert!(!v[3].pass);
}

#[test]
fn terciles_rank_by_income_and_skip_rows_without_one() {
    let row = |income| HeldOut {
        code: String::new(),
        donor: String::new(),
        income,
        imputed: [0.0; 4],
        any_donor: [0.0; 4],
        donors: 0,
    };
    let rows: Vec<HeldOut> = [
        Some(5.0),
        None,
        Some(1.0),
        Some(9.0),
        Some(3.0),
        Some(7.0),
        Some(2.0),
    ]
    .map(row)
    .to_vec();
    assert_eq!(
        terciles(&rows),
        [Some(1), None, Some(0), Some(2), Some(1), Some(2), Some(0)]
    );
}
