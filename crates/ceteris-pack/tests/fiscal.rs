//! The fiscal tables' builder on made-up sources with hand-worked values (RFCs 0545 to 0552, 0578).

mod common;

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

use ceteris_pack::cache::Cache;
use ceteris_pack::econ::fiscal::{self, GDP, Inputs, Places, Row, SPENDING, WDI, columns, rows};
use ceteris_pack::read::ByYear;
use ceteris_pack::read::people::Observed;

type Codes = BTreeMap<String, BTreeMap<String, ByYear>>;

fn set(codes: &mut Codes, area: &str, year: i64, values: &[(&str, f64)]) {
    for (code, v) in values {
        codes
            .entry((*code).into())
            .or_default()
            .entry(area.into())
            .or_default()
            .insert(year, *v);
    }
}

fn map(v: &[(&str, f64)]) -> BTreeMap<String, f64> {
    v.iter().map(|(k, x)| ((*k).to_owned(), *x)).collect()
}

/// FRA reports everything through Eurostat; AUS by fiscal year through the OECD; KEN has WDI
/// alone; TCD only a debt and a balance; ERI nothing. KWT, SAU and IRN live off oil: KWT's revenue is
/// of 1998, SAU has none and IRN no balance. SDN's revenue is in another unit than its GDP.
fn inputs() -> Inputs {
    let mut i = Inputs::default();
    for (code, v) in [
        ("_T", 40.0),
        ("T_1100", 8.0),
        ("T_1200", 2.0),
        ("T_1300", 1.0),
        ("T_2000", 15.0),
        ("T_3000", 1.0),
        ("T_5100", 10.0),
        ("T_5110", 8.0),
        ("T_5111", 7.0),
        ("T_5112", 0.6),
        ("T_5113", 0.4),
        ("T_5121", 1.5),
        ("T_5123", 0.0),
    ] {
        set(&mut i.revenue, "FRA", 2000, &[(code, v)]);
    }
    // July 1999 to June 2000 and the year after it: calendar 2000 is the mean
    for (y, scale) in [(1999, 0.9), (2000, 1.1)] {
        let v = [
            ("_T", 30.0),
            ("T_1100", 12.0),
            ("T_1200", 6.0),
            ("T_5100", 7.0),
            ("T_5110", 3.5),
            ("T_5121", 2.8),
            ("T_5123", 0.3),
            ("T_5124", 0.2),
        ]
        .map(|(c, x)| (c, scale * x));
        set(&mut i.revenue, "AUS", y, &v);
    }
    i.corporate_rate
        .insert("FRA".into(), ByYear::from([(2000, 37.8)]));
    i.corporate_rate
        .insert("AUS".into(), ByYear::from([(2000, 34.0)]));
    i.vat_rate = map(&[("FRA", 20.6)]);

    // money: total revenue 500 of a GDP of 1000, rent 5
    set(
        &mut i.main,
        "FRA",
        2000,
        &[("TR", 500.0), ("D45REC", 5.0), ("TR_PC", 50.0)],
    );
    // Australia's taxes 300 stand for 30% of GDP, so revenue 360 is 36% and rent 10 is 1%
    for y in [1999, 2000] {
        let v = [
            ("OTR", 360.0),
            ("D2", 120.0),
            ("D5", 180.0),
            ("D45", 10.0),
            ("D61", 0.0),
            ("D91", 0.0),
        ];
        set(&mut i.accounts, "AUS", y, &v);
    }
    let functions = [
        ("_T", 520.0),
        ("GF01", 80.0),
        ("GF0107", 30.0),
        ("GF02", 20.0),
        ("GF03", 10.0),
        ("GF04", 40.0),
        ("GF0403", 4.0),
        ("GF05", 10.0),
        ("GF06", 14.0),
        ("GF07", 80.0),
        ("GF08", 6.0),
        ("GF09", 60.0),
        ("GF10", 200.0),
        ("GF1002", 110.0),
        ("GF1003", 10.0),
    ];
    set(&mut i.functions[0], "FRA", 2000, &functions);
    // economies that are no pack country
    set(&mut i.functions[1], "XXX", 2000, &functions);
    set(
        &mut i.non_tax,
        "XXX",
        2000,
        &[("T_NTR_BA", 0.5), ("T_NONTAX", 4.0)],
    );

    for (area, debt, primary, overall) in [
        ("FRA", 60.0, 1.0, -2.0),
        ("AUS", 24.0, 2.0, 1.0),
        ("KEN", 50.0, 1.0, -1.0),
        ("TCD", 0.0, 0.5, 0.0),
    ] {
        set(&mut i.fiscal_space, area, 1999, &[("ggdy", debt)]);
        set(
            &mut i.fiscal_space,
            area,
            2000,
            &[("pby", primary), ("fby", overall)],
        );
        set(&mut i.wdi, area, 1999, &[(GDP, 95.0)]);
        set(&mut i.wdi, area, 2000, &[(GDP, 100.0)]);
    }
    // KEN: revenue 20% of GDP, 30% of it income taxes, 40% goods, 15% trade, 10% other
    for y in [2000, 2001] {
        let v = [
            (WDI[0], 20.0),
            (WDI[1], 30.0),
            (WDI[2], 40.0),
            (WDI[3], 15.0),
            (WDI[5], 10.0),
        ];
        set(&mut i.wdi, "KEN", y, &v);
        set(&mut i.wdi, "KEN", y, &[(WDI[4], 0.0), (WDI[6], 12.0)]);
    }
    set(&mut i.wdi, "KEN", 2000, &[(WDI[7], 5.0), (WDI[8], 2.0)]);
    // the spending of their own accounts: 17 + 1 less 2.4 of interest, 1.3 times consumption
    let spending = [(SPENDING[0], 12.0), (SPENDING[1], 17.0), (SPENDING[2], 1.0)];
    set(&mut i.wdi, "KEN", 2000, &spending);
    set(&mut i.wdi, "TCD", 2000, &[(SPENDING[0], 10.0)]);
    for (area, year, revenue, income, goods, interest, consumption, expense, net) in [
        // spending 45 + 3 less 2, a ratio of 46 to 30
        ("KWT", 1998, 40.0, 2.0, 0.0, 5.0, 30.0, 45.0, 3.0),
        ("IRN", 2000, 21.0, 13.0, 7.0, 10.0, 13.0, 15.0, 4.0),
        ("SDN", 1999, 799.0, 14.5, 35.0, 9.0, 6.5, 759.0, 83.0),
    ] {
        let v = [
            (WDI[0], revenue),
            (WDI[1], income),
            (WDI[2], goods),
            (WDI[3], 3.0),
            (WDI[6], interest),
            (SPENDING[0], consumption),
            (SPENDING[1], expense),
            (SPENDING[2], net),
        ];
        set(&mut i.wdi, area, year, &v);
    }
    for (area, consumption) in [("KWT", 20.0), ("SAU", 26.0), ("SDN", 18.0)] {
        set(&mut i.wdi, area, 2000, &[(SPENDING[0], consumption)]);
    }
    for (area, oil, gas) in [
        ("KWT", 50.0, 1.0),
        ("SAU", 41.0, 1.0),
        ("IRN", 8.0, 3.0),
        ("SDN", 7.0, 0.0),
    ] {
        set(
            &mut i.wdi,
            area,
            2000,
            &[(SPENDING[3], oil), (SPENDING[4], gas)],
        );
    }
    for (area, balance) in [("KWT", 50.0), ("SAU", 7.0), ("SDN", 0.5)] {
        set(&mut i.fiscal_space, area, 1999, &[("ggdy", 20.0)]);
        let v = [("pby", balance), ("fby", balance - 1.0)];
        set(&mut i.fiscal_space, area, 2000, &v);
    }
    i.military.insert("KEN".into(), ByYear::from([(2000, 1.5)]));
    for (area, share) in [("FRA", 0.15), ("KEN", 0.34), ("AUS", 0.14)] {
        i.shadow.insert(area.into(), ByYear::from([(2000, share)]));
    }
    i
}

const COUNTRIES: [&str; 9] = [
    "FRA", "AUS", "KEN", "TCD", "ERI", "KWT", "SAU", "IRN", "SDN",
];

fn built(inputs: &Inputs) -> Result<Vec<Row>, String> {
    let countries: Vec<(String, String)> = COUNTRIES.map(|c| (c.to_owned(), c.to_owned())).into();
    let regions = [
        ("FRA", "E"),
        ("AUS", "P"),
        ("KEN", "S"),
        ("TCD", "S"),
        ("ERI", "S"),
        ("KWT", "M"),
        ("SAU", "M"),
        ("IRN", "M"),
        ("SDN", "M"),
    ];
    let obs = Observed {
        gdp_per_capita: map(&[
            ("FRA", 22000.0),
            ("AUS", 21000.0),
            ("KEN", 400.0),
            ("TCD", 160.0),
            ("ERI", 150.0),
            ("KWT", 15000.0),
            ("SAU", 10000.0),
            ("IRN", 4000.0),
            ("SDN", 390.0),
        ]),
        region: regions.map(|(c, r)| (c.to_owned(), r.to_owned())).into(),
        ..Observed::default()
    };
    let mining = map(&[
        ("FRA", 0.01),
        ("AUS", 0.05),
        ("KEN", 0.01),
        ("TCD", 0.02),
        ("ERI", 0.0),
        ("KWT", 0.0),
        ("SAU", 0.0),
        ("IRN", 0.0),
        ("SDN", 0.0),
    ]);
    let places = Places {
        countries: &countries,
        iso: &BTreeMap::new(),
        obs: &obs,
        gdp: &obs.gdp_per_capita,
        mining: &mining,
    };
    rows(inputs, &places, 2000).map(|(r, report)| {
        eprintln!("{report}");
        r
    })
}

fn near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 1e-12, "{what}: {a}, expected {b}");
}

#[test]
fn a_country_with_every_source_uses_its_own() {
    let r = built(&inputs()).unwrap().remove(0);
    // unallocated income taxes follow 8 to 2
    near(r.revenue[0], 0.088, "income");
    near(r.revenue[1], 0.16, "payroll");
    near(r.revenue[2], 0.08, "VAT and sales");
    near(r.revenue[3], 0.022, "corporate");
    near(r.revenue[5], 0.015, "excises");
    near(r.revenue[6], 0.005, "royalties");
    near(r.unrated, 0.01, "unrated");
    near(r.rate[0], 0.206, "VAT rate");
    near(r.rate[1], 0.378, "corporate rate");
    assert!(!r.revenue_imputed && !r.revenue_split && !r.royalty_imputed && r.cofog);
    near(r.other_revenue, 0.5 - 0.37, "other revenue");
    near(r.debt, 0.6 * 0.95, "debt");
    // interest is 30/520 of spending, which is revenue 50% and a deficit of 2%
    near(r.interest_rate, 30.0 / 520.0 * 0.52 / 0.57, "interest");
    assert!(!r.interest_net && !r.interest_imputed);
    // the categories close the budget at the primary balance
    near(r.spending.iter().sum(), 0.49, "primary spending");
    let primary = 520.0 - 30.0 - 4.0;
    near(r.spending[0], 0.49 * 120.0 / primary, "pensions");
    near(r.spending[3], 0.49 * 80.0 / primary, "social transfers");
    near(r.spending[5], 0.49 * 60.0 / primary, "infrastructure");
    near(r.spending[7], 0.49 * 66.0 / primary, "general services");
    assert_eq!(r.spending[6], 0.0);
}

#[test]
fn a_fiscal_year_reporter_reads_calendar_2000() {
    let r = built(&inputs()).unwrap().remove(1);
    near(r.revenue[0], 0.12, "income");
    near(r.revenue[4], 0.005, "tariffs");
    near(r.revenue[6], 0.01, "royalties");
    near(
        r.other_revenue,
        0.36 - (0.12 + 0.06 + 0.035 + 0.028 + 0.005 + 0.01),
        "other",
    );
    assert!(!r.fiscal_year_single);
    // no VAT receipts, so no VAT rate; net interest is primary less overall balance
    assert_eq!(r.rate, [0.0, 0.34]);
    assert!(r.interest_net);
    near(r.interest_rate, 0.01 / (0.24 * 0.95), "interest");
    // no COFOG and no series of its own: the donor's composition fills the level
    assert!(!r.cofog);
    near(r.spending.iter().sum(), 0.34, "primary spending");
}

#[test]
fn wdi_groups_are_split_as_the_donors_and_the_rest_is_a_donors() {
    let all = built(&inputs()).unwrap();
    let k = &all[2];
    assert!(k.revenue_split && !k.revenue_imputed);
    // the donor by income over all regions is Australia: income 2 to 1, goods 0.5 and 0.4
    near(k.revenue[0], 0.06 * 2.0 / 3.0, "income");
    near(k.revenue[3], 0.06 / 3.0, "corporate");
    near(k.revenue[2], 0.08 * 0.5, "VAT and sales");
    near(k.revenue[5], 0.08 * 0.4, "excises");
    near(k.revenue[4], 0.03, "tariffs");
    assert!(k.royalty_imputed);
    near(k.revenue[6], 0.01 / 0.05 * 0.01, "royalties");
    // WDI's interest is a share of WDI's own revenue
    near(k.interest_rate, 0.12 * 0.2 / (0.5 * 0.95), "interest");
    near(k.spending[2], 0.05, "education");
    near(k.spending[1], 0.02, "health");
    near(k.spending[4], 0.015, "defence");
    assert_eq!(
        k.spending_imputed,
        [true, false, false, true, false, true, false, true]
    );
    near(
        k.spending.iter().sum(),
        k.revenue.iter().sum::<f64>() + k.other_revenue - 0.01,
        "closure",
    );

    let t = &all[3];
    assert!(t.revenue_imputed && t.other_revenue_imputed && !t.debt_missing);
    assert_eq!((t.debt, t.revenue_year), (0.0, 0));
    // no interest rate can be read off a zero debt
    assert!(t.interest_imputed);
    near(t.interest_rate, k.interest_rate, "Kenya's rate");
    let e = &all[4];
    assert!(e.debt_missing && e.primary_balance_imputed && e.informality_imputed);
    assert_eq!((e.debt, e.revenue[6]), (0.0, 0.0));
    for r in &all {
        let revenue = r.revenue.iter().sum::<f64>() + r.other_revenue;
        near(
            r.spending.iter().sum::<f64>(),
            revenue - r.primary_balance,
            "closure",
        );
    }
}

/// Revenue of 1998 less the balance of 2000 would leave Kuwait without spending: its spending is
/// consumption times what its own accounts of 1998 show, and revenue pays for it and the balance.
#[test]
fn revenue_of_another_year_than_the_balance_closes_at_the_spending() {
    let all = built(&inputs()).unwrap();
    let k = &all[5];
    near(
        k.spending.iter().sum(),
        0.2 * 46.0 / 30.0,
        "Kuwait's spending",
    );
    near(
        k.revenue.iter().sum::<f64>() + k.other_revenue,
        0.2 * 46.0 / 30.0 + 0.5,
        "its revenue",
    );
    assert!(k.other_revenue_imputed && !k.revenue_imputed && !k.primary_balance_imputed);
    near(
        k.revenue[0] + k.revenue[3],
        0.4 * 0.02,
        "its own income taxes",
    );

    // an oil state without revenue: the taxes of Kuwait and the middle ratio of Kenya's, Iran's and
    // Kuwait's, never the taxes of a richer neighbour that lives off them
    let s = &all[6];
    assert!(s.revenue_imputed && s.other_revenue_imputed);
    near(s.revenue[0], k.revenue[0], "Saudi Arabia's income taxes");
    near(s.spending.iter().sum(), 0.26 * 16.9 / 13.0, "its spending");
    near(s.primary_balance, 0.07, "its balance");

    // a balance the workbook lacks is the one of the country's own accounts of 2000
    let i = &all[7];
    near(i.primary_balance, 0.21 - 0.169, "Iran's balance");
    near(i.spending.iter().sum(), 0.169, "its spending");
    assert!(!i.primary_balance_imputed && !i.other_revenue_imputed);
}

#[test]
fn a_revenue_in_another_unit_is_no_revenue() {
    let d = built(&inputs()).unwrap().remove(8);
    assert!(d.revenue_imputed && d.other_revenue_imputed);
    near(d.spending.iter().sum(), 0.18 * 1.3, "Sudan's spending");
    // spending above GDP stops the build, as spending below zero does
    let mut i = inputs();
    set(&mut i.wdi, "SDN", 2000, &[(SPENDING[0], 99.0)]);
    let e = built(&i).unwrap_err();
    assert!(e.contains("SDN: primary spending"), "{e}");
}

/// ADR 1319: a donor's taxes never come to more than the country's own spending and balance.
#[test]
fn a_donors_taxes_give_way_to_the_spending() {
    let mut i = inputs();
    let tcd = |i: &Inputs| built(i).unwrap()[3].clone();
    let sum = |r: &Row| r.revenue.iter().sum::<f64>();
    let before = tcd(&i);
    set(&mut i.wdi, "TCD", 2000, &[(SPENDING[0], 5.0)]);
    let after = tcd(&i);
    let spent = after.spending.iter().sum::<f64>();
    near(spent, 0.05 * 1.3, "spending");
    near(after.other_revenue, 0.0, "other revenue");
    near(sum(&after), spent + 0.005, "revenue");
    assert!(sum(&after) < sum(&before));
    // the same taxes in the same parts
    for k in 0..after.revenue.len() {
        let part = |r: &Row| r.revenue[k] / sum(r);
        near(part(&after), part(&before), "a tax's part");
    }
}

/// ADR 1321: what an oil state takes above a donor's tax on persons comes from its oil companies.
#[test]
fn oil_companies_pay_most_of_an_oil_states_income_tax() {
    // income taxes of 80 and 90 percent of a revenue of 60% of GDP, in persons and companies
    let split = |percent: f64, oil: f64| {
        let mut i = inputs();
        set(
            &mut i.wdi,
            "IRN",
            2000,
            &[
                (WDI[0], 60.0),
                (WDI[1], percent),
                (WDI[2], 1.0),
                (SPENDING[3], oil),
            ],
        );
        let r = built(&i).unwrap()[7].revenue;
        near(r[0] + r[3], percent / 100.0 * 0.6, "both");
        r[0]
    };
    // with the oil, persons pay the donor's part of GDP whatever the whole is; without, its share
    near(
        split(80.0, 8.0),
        split(90.0, 8.0),
        "persons of an oil state",
    );
    near(
        split(90.0, 0.0),
        split(80.0, 0.0) * 9.0 / 8.0,
        "persons elsewhere",
    );
    assert!(split(80.0, 8.0) < split(80.0, 0.0));
}

/// A value that is no number stops the build, as the reader of the pack would stop the run.
#[test]
fn a_budget_without_a_number_stops_the_build() {
    let mut i = inputs();
    set(&mut i.fiscal_space, "TCD", 2000, &[("pby", f64::NAN)]);
    assert!(
        built(&i)
            .unwrap_err()
            .contains("TCD: primary spending of NaN")
    );
}

/// Revenue of 20% of GDP less a balance of 1% does not pay for a consumption of 25%: grants or a part
/// of government are missing from it, and the country's own accounts give the spending.
#[test]
fn revenue_that_does_not_pay_for_consumption_is_not_the_total() {
    let mut i = inputs();
    set(
        &mut i.wdi,
        "KEN",
        2000,
        &[(SPENDING[0], 25.0), (SPENDING[1], 40.0)],
    );
    let k = built(&i).unwrap().remove(2);
    near(k.spending.iter().sum(), 0.4 + 0.01 - 0.024, "its spending");
    assert!(k.other_revenue_imputed && !k.revenue_imputed);
}

#[test]
fn a_group_nobody_reports_and_a_negative_budget_stop_the_build() {
    let mut i = inputs();
    i.functions[0].remove("GF0403");
    let e = built(&i).unwrap_err();
    assert!(e.contains("GF0403"), "{e}");
    let mut i = inputs();
    set(&mut i.fiscal_space, "FRA", 2000, &[("pby", 60.0)]);
    let e = built(&i).unwrap_err();
    assert!(e.contains("FRA: primary spending"), "{e}");
    // every country that fails is named
    set(&mut i.fiscal_space, "AUS", 2000, &[("pby", 60.0)]);
    let e = built(&i).unwrap_err();
    assert!(
        e.contains("FRA: primary spending") && e.contains("AUS: primary spending"),
        "{e}"
    );
}

#[test]
fn the_columns_are_keyed_by_country_and_instrument_or_category() {
    let r = built(&inputs()).unwrap();
    let [revenue, fiscal, spending] = columns(&r);
    let names = |t: &[(String, arrow_array::ArrayRef)]| {
        t.iter().map(|c| c.0.clone()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(
        names(&revenue),
        "country instrument revenue unrated_revenue statutory_rate rate_published informality \
         year revenue_imputed revenue_split informality_imputed"
    );
    assert_eq!(
        names(&fiscal),
        "country debt primary_balance other_revenue interest_rate debt_missing \
         primary_balance_imputed other_revenue_imputed interest_net interest_imputed \
         fiscal_year_single"
    );
    assert_eq!(
        names(&spending),
        "country category spending year cofog spending_imputed"
    );
    assert!(revenue.iter().all(|c| c.1.len() == 8 * COUNTRIES.len()));
    assert!(fiscal.iter().all(|c| c.1.len() == COUNTRIES.len()));
}

/// Rows of an SDMX CSV: `dims` are its fixed columns, `key` and `area` the open ones.
fn csv(path: &Path, dims: &[(&str, &str)], key: &str, area: &str, codes: &Codes, skip: &[&str]) {
    let (names, values): (Vec<&str>, Vec<&str>) = dims.iter().copied().unzip();
    let mut text = format!("{},{key},{area},TIME_PERIOD,OBS_VALUE\n", names.join(","));
    for (code, series) in codes.iter().filter(|(c, _)| !skip.contains(&c.as_str())) {
        for (a, by_year) in series {
            for (y, v) in by_year {
                writeln!(text, "{},{code},{a},{y},{v}", values.join(",")).unwrap();
            }
        }
    }
    // a row of another sector of the same table is not general government
    writeln!(text, "{},X,X,2000,1", vec!["other"; dims.len()].join(",")).unwrap();
    std::fs::write(path, text).unwrap();
}

fn one(code: &str, series: &BTreeMap<String, ByYear>) -> Codes {
    BTreeMap::from([(code.to_owned(), series.clone())])
}

/// Writes `i` as the files the build fetches.
fn files(dir: &Path, i: &Inputs) {
    let p = |name: &str| dir.join(name);
    let (sector, year) = (("SECTOR", "S13"), ("FREQ", "A"));
    let ratio = [
        ("UNIT_MEASURE", "PT_B1GQ"),
        ("CTRY_SPECIFIC_REVENUE", "_T"),
        sector,
        year,
    ];
    let money = [("UNIT_MEASURE", "XDC"), sector, year];
    let revenue = [&ratio[..], &[("MEASURE", "TAX_REV")]].concat();
    csv(
        &p(fiscal::REVENUE),
        &revenue,
        "STANDARD_REVENUE",
        "REF_AREA",
        &i.revenue,
        &[],
    );
    let non_tax = [&ratio[..], &[("MEASURE", "NONTAX_REV")]].concat();
    for (name, codes) in fiscal::NON_TAX.iter().zip([&i.non_tax, &Codes::new()]) {
        csv(
            &p(name),
            &non_tax,
            "STANDARD_REVENUE",
            "REF_AREA",
            codes,
            &[],
        );
    }
    let rates = one("CIT_C", &i.corporate_rate);
    let dims = [("TARGETING", "ST"), sector, year];
    csv(
        &p(fiscal::CORPORATE_RATES),
        &dims,
        "MEASURE",
        "REF_AREA",
        &rates,
        &[],
    );
    let dims = [
        &money[..],
        &[("TRANSACTION", "OTE"), ("ACCOUNTING_ENTRY", "D")],
    ]
    .concat();
    csv(
        &p(fiscal::FUNCTIONS),
        &dims,
        "EXPENDITURE",
        "REF_AREA",
        &i.functions[1],
        &[],
    );
    let dims = [&money[..], &[("ACCOUNTING_ENTRY", "C")]].concat();
    csv(
        &p(fiscal::ACCOUNTS),
        &dims,
        "TRANSACTION",
        "REF_AREA",
        &i.accounts,
        &[],
    );

    // Eurostat's own codes: France as FR, the total as TOTAL
    let euro = |codes: &Codes| -> Codes {
        let geo = |s: &BTreeMap<String, ByYear>| {
            s.iter()
                .map(|(a, v)| (a.replace("FRA", "FR"), v.clone()))
                .collect()
        };
        codes
            .iter()
            .map(|(c, s)| (c.replace("_T", "TOTAL"), geo(s)))
            .collect()
    };
    let dims = [
        ("freq", "A"),
        ("sector", "S13"),
        ("unit", "MIO_NAC"),
        ("na_item", "TE"),
    ];
    csv(
        &p(fiscal::EUROSTAT_FUNCTIONS),
        &dims,
        "cofog99",
        "geo",
        &euro(&i.functions[0]),
        &[],
    );
    let dims = [("freq", "A"), ("sector", "S13"), ("unit", "MIO_NAC")];
    csv(
        &p(fiscal::EUROSTAT_MAIN),
        &dims,
        "na_item",
        "geo",
        &euro(&i.main),
        &["TR_PC"],
    );
    let percent = i.main["TR_PC"]["FRA"][&2000];
    let mut text = std::fs::read_to_string(p(fiscal::EUROSTAT_MAIN)).unwrap();
    writeln!(text, "A,S13,PC_GDP,TR,FR,2000,{percent}").unwrap();
    std::fs::write(p(fiscal::EUROSTAT_MAIN), text).unwrap();

    let sheets: Vec<(&str, Vec<common::Row>)> = i
        .fiscal_space
        .iter()
        .map(|(name, series)| {
            let row = |(code, by_year): (&&'static str, &ByYear)| {
                let mut row = vec![("Country Code", common::V::T(code))];
                for (y, v) in by_year {
                    row.push((if *y == 1999 { "1999" } else { "2000" }, common::V::N(*v)));
                }
                row
            };
            let known = COUNTRIES.iter().filter_map(|c| Some((c, series.get(*c)?)));
            (name.as_str(), known.map(row).collect())
        })
        .collect();
    common::write_rows(&p(fiscal::FISCAL_SPACE), &sheets);
    let line = |name: &str, years: usize, v: &str| {
        format!("1 {name}{}\n", format!(" {v}").repeat(years + 1))
    };
    let shadow = [
        ("Table 3.3.1", "Kenya", 8, "34"),
        ("Table 3.3.2", "Bahrain", 8, "18"),
        ("Table 3.3.3", "France", 9, "15"),
        ("Table 3.3.4", "Australia", 9, "14"),
    ]
    .map(|(table, name, years, v)| {
        let title =
            format!("{table}. Ranking of 1 Countries According to Size of the Shadow Economy");
        format!("{title}\n{}", line(name, years, v))
    })
    .concat();
    std::fs::write(p(fiscal::SHADOW), shadow).unwrap();

    let mut text =
        "Entity,Code,Year,Military expenditure (% of GDP),World region according to OWID\n"
            .to_owned();
    for (code, by_year) in &i.military {
        writeln!(text, "{code},{code},2000,{},Region", by_year[&2000]).unwrap();
    }
    std::fs::write(p(fiscal::MILITARY), text).unwrap();

    for indicator in WDI.iter().chain(&SPENDING).chain([&GDP]) {
        let none = BTreeMap::new();
        let series = i.wdi.get(*indicator).unwrap_or(&none);
        let mut text =
            "\"Country Name\",\"Country Code\",\"1998\",\"1999\",\"2000\",\"2001\"\n".to_owned();
        for (code, by_year) in series {
            let v = [1998, 1999, 2000, 2001]
                .map(|y| by_year.get(&y).map_or(String::new(), f64::to_string));
            writeln!(
                text,
                "\"{code}\",\"{code}\",{}",
                v.map(|v| format!("\"{v}\"")).join(",")
            )
            .unwrap();
        }
        let zip = p(&format!("wdi_{indicator}.zip"));
        common::write_zip(&zip, &[("API_x.csv", &text)]);
    }
}

#[test]
fn the_fetched_files_read_back_as_the_inputs() {
    let dir = tempfile::tempdir().unwrap();
    let expected = inputs();
    files(dir.path(), &expected);
    let iso3 = BTreeMap::from([("FR".to_owned(), "FRA".to_owned())]);
    let cache = Cache::fixture(dir.path());
    let mut got = fiscal::load(&cache, &iso3, 2000).unwrap().unwrap();
    assert_eq!(got.shadow.len(), 4);
    for (code, by_year) in &expected.shadow {
        near(got.shadow[code][&2000], by_year[&2000], code);
    }
    assert_eq!(got.vat_rate["FRA"], 20.6);
    // the files and the repository hold more of these two than the made-up countries
    got.shadow.clone_from(&expected.shadow);
    got.vat_rate.clone_from(&expected.vat_rate);
    got.wdi.retain(|_, s| !s.is_empty());
    assert_eq!(got, expected);
    assert_eq!(built(&got).unwrap(), built(&expected).unwrap());

    // a code that no row has is no country without data
    let mut short = expected.clone();
    short.accounts.remove("D5");
    files(dir.path(), &short);
    let e = fiscal::load(&cache, &iso3, 2000).unwrap_err();
    assert!(e.contains("no values of D5"), "{e}");

    // an origin without curated VAT rates, or a missing file, gives a pack without the tables
    assert_eq!(fiscal::load(&cache, &iso3, 2005).unwrap(), None);
    std::fs::remove_file(dir.path().join(fiscal::SHADOW)).unwrap();
    assert_eq!(fiscal::load(&cache, &iso3, 2000).unwrap(), None);
}
