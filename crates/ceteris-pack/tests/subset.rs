//! `pack subset` on a synthetic pack: countries A, B, C and D; A and B are kept.

use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, StringArray, UInt8Array, UInt32Array};
use ceteris_pack::subset::{Config, Table, read, schema, subset};
use ceteris_pack::table;

const NONE: u32 = u32::MAX;

fn f(v: &[f64]) -> ArrayRef {
    Arc::new(Float64Array::from(v.to_vec()))
}
fn u(v: &[u32]) -> ArrayRef {
    Arc::new(UInt32Array::from(v.to_vec()))
}
fn b(v: &[u8]) -> ArrayRef {
    Arc::new(UInt8Array::from(v.to_vec()))
}
fn s(v: &[&str]) -> ArrayRef {
    Arc::new(StringArray::from(v.to_vec()))
}
fn flags(v: &[bool]) -> ArrayRef {
    Arc::new(BooleanArray::from(v.to_vec()))
}

fn put(dir: &Path, name: &str, cols: Vec<(&str, ArrayRef)>) {
    let batch = table::batch(cols.into_iter().map(|(n, a)| (n.to_owned(), a)).collect()).unwrap();
    table::write(&dir.join(name), &batch, &Default::default()).unwrap();
}

/// Countries A B C D (indices 0..4); provinces A0 A1 B0 C0 D0; nodes: one per province, then a
/// sea node; edges chain them.
fn pack(dir: &Path) {
    put(
        dir,
        "provinces.arrow",
        vec![
            ("id", s(&["a0", "a1", "b0", "c0", "d0"])),
            ("country", s(&["A", "A", "B", "C", "D"])),
            ("lon", f(&[0.0, 1.0, 2.0, 10.0, 20.0])),
            ("lat", f(&[0.0, 0.0, 0.0, 0.0, 0.0])),
        ],
    );
    put(
        dir,
        "countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "D"])),
            ("name", s(&["a", "b", "c", "d"])),
            ("sovereign", s(&["A", "B", "C", "D"])),
            ("sovereign_name", s(&["a", "b", "c", "d"])),
            ("colour", b(&[0, 1, 2, 3])),
        ],
    );
    put(
        dir,
        "cells.arrow",
        vec![("cell", u(&[1, 2, 3, 4])), ("province", u(&[0, 2, 3, 4]))],
    );
    put(dir, "counties.arrow", vec![("province", u(&[1, 4, NONE]))]);
    put(
        dir,
        "nodes.arrow",
        vec![
            ("kind", b(&[0, 0, 0, 0, 0, 4])),
            ("province", u(&[0, 1, 2, 3, 4, NONE])),
            ("lon", f(&[0.0, 1.0, 2.0, 10.0, 20.0, 15.0])),
            ("lat", f(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])),
            ("label", s(&["n0", "n1", "n2", "n3", "n4", "sea"])),
            ("sea_zone", u(&[NONE, NONE, NONE, NONE, NONE, 0])),
        ],
    );
    put(
        dir,
        "edges.arrow",
        vec![
            ("a", u(&[0, 1, 2, 3, 5])),
            ("b", u(&[1, 2, 3, 4, 2])),
            ("mode", b(&[0, 0, 0, 0, 2])),
            ("length_km", f(&[1.0; 5])),
            ("tri_m", f(&[0.0; 5])),
            ("chokepoint", b(&[0; 5])),
        ],
    );
    put(dir, "sea_zones.arrow", vec![("h3", s(&["z"]))]);
    put(dir, "chokepoints.arrow", vec![("name", s(&["c"]))]);
    put(dir, "econ_goods.arrow", vec![("name", s(&["g"]))]);
    put(dir, "econ_supply_shocks.arrow", vec![("good", b(&[0]))]);
    put(
        dir,
        "econ_countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "D"])),
            ("gdp", f(&[10.0, 20.0, 30.0, 10.0])),
            ("fd_0", f(&[0.5, 0.5, 0.2, 0.6])),
            ("owner_0", f(&[0.0, 0.1, 0.2, 0.3])),
            ("owner_1", f(&[0.1, 0.0, 0.2, 0.3])),
            ("owner_2", f(&[0.1, 0.1, 0.0, 0.1])),
            ("owner_3", f(&[0.2, 0.2, 0.2, 0.0])),
            ("x_imputed", flags(&[false, false, true, false])),
            ("x_source", s(&["a", "b", "c", "d"])),
        ],
    );
    put(
        dir,
        "econ_io.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("input", b(&[0; 4])),
            ("good", b(&[0; 4])),
            ("a", f(&[0.1, 0.2, 0.3, 0.5])),
        ],
    );
    put(
        dir,
        "econ_provinces.arrow",
        vec![
            ("population", f(&[1.0, 2.0, 3.0, 4.0, 5.0])),
            ("va_0", f(&[1.0, 2.0, 3.0, 4.0, 12.0])),
        ],
    );
    put(
        dir,
        "econ_pops.arrow",
        vec![
            ("province", u(&[0, 2, 3, 4])),
            ("edu", b(&[0; 4])),
            ("population", f(&[1.0, 3.0, 4.0, 5.0])),
        ],
    );
    let (mut imp, mut exp, mut grp, mut rate, mut agr, mut imputed) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for i in 0..4u32 {
        for j in 0..4u32 {
            imp.push(i);
            exp.push(j);
            grp.push(0u8);
            rate.push(f64::from(i * 4 + j));
            agr.push(i == 3);
            imputed.push(false);
        }
    }
    put(
        dir,
        "econ_tariffs.arrow",
        vec![
            ("importer", u(&imp)),
            ("exporter", u(&exp)),
            ("group", b(&grp)),
            ("rate", f(&rate)),
            ("agreement", flags(&agr)),
            ("imputed", flags(&imputed)),
        ],
    );
    put(
        dir,
        "gateways.arrow",
        vec![
            ("node", u(&[1, 3, 4])),
            ("country", u(&[0, 2, 3])),
            ("kind", b(&[0, 0, 0])),
            ("mass", f(&[1.0, 2.0, 3.0])),
        ],
    );
    put(
        dir,
        "econ_home_shares.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("good", b(&[0; 4])),
            ("home_share", f(&[0.9, 0.8, 0.5, f64::NAN])),
            ("absorption", f(&[1.0, 2.0, 3.0, f64::NAN])),
            ("icio", flags(&[true, true, true, false])),
        ],
    );
    let dates = |v: &[Option<&str>]| -> ArrayRef { Arc::new(StringArray::from(v.to_vec())) };
    put(
        dir,
        "econ_currencies.arrow",
        vec![
            ("country", s(&["A", "A", "B", "C", "D"])),
            ("currency", s(&["AAA", "EUR", "EUR", "CCC", "DDD"])),
            ("from", dates(&[None, Some("2002-01-01"), None, None, None])),
            ("to", dates(&[Some("2002-01-01"), None, None, None, None])),
        ],
    );
    monetary(dir, Some("EUR"));
    std::fs::write(
        dir.join("manifest.json"),
        r#"{"pack_format":3,"year":2000,"sources":[
            {"source":"baci","name":"b.zip","sha256":"1"},
            {"source":"epr-v1","name":"e.zip","sha256":"2"},
            {"source":"exiobase-3","name":"x.zip","sha256":"3"}],
            "lineage":{"provinces.arrow":["baci","epr-v1"],"econ_io.arrow":["baci","exiobase-3"]}}"#,
    )
    .unwrap();
}

/// `econ_monetary` with AAA pegged to `aaa_anchor`, EUR and CCC on HLW's euro-area and US starts
/// and DDD on their mean.
fn monetary(dir: &Path, aaa_anchor: Option<&str>) {
    let text = |v: &[Option<&str>]| -> ArrayRef { Arc::new(StringArray::from(v.to_vec())) };
    put(
        dir,
        "econ_monetary.arrow",
        vec![
            ("currency", s(&["AAA", "EUR", "CCC", "DDD"])),
            ("regime", s(&["peg", "float", "float", "float"])),
            ("anchor", text(&[aaa_anchor, None, None, None])),
            ("irr_class", b(&[1, 4, 4, 4])),
            ("regime_source", s(&["band", "none", "none", "none"])),
            ("r_star", f(&[0.025, 0.02, 0.03, 0.025])),
            ("g", f(&[0.022, 0.018, 0.031, 0.022])),
            ("r_star_source", s(&["mean", "ea", "us", "mean"])),
            ("pi_star", f(&[0.03, 0.02, 0.02, 0.02])),
            ("pi_star_source", s(&["t", "t", "t", "t"])),
            ("a_pi", f(&[0.9, 0.5, 0.5, 0.5])),
            ("a_y", f(&[0.3, 0.5, 0.5, 0.5])),
            ("slopes_source", s(&["e", "e", "e", "e"])),
        ],
    );
}

const CONFIG: &str = r#"
countries = ["A", "B"]
row = "ROW"
cap_mb = 25
exclude_sources = ["epr*", "exiobase*"]
[rules.econ_countries]
code = "const:ROW"
gdp = "sum"
fd_0 = "mean"
"owner_*" = "mean"
"*_imputed" = "any"
"*_source" = "first"
__country = "key"
[rules.provinces]
id = "const:ROW-0"
country = "const:ROW"
lon = "mean"
lat = "mean"
[rules.econ_provinces]
population = "sum"
va_0 = "sum"
[rules.econ_pops]
province = "key"
edu = "key"
population = "sum"
[rules.econ_io]
country = "key"
input = "key"
good = "key"
a = "mean"
[rules.econ_tariffs]
importer = "key"
exporter = "key"
group = "key"
rate = "mean"
agreement = "any"
imputed = "any"
[rules.econ_home_shares]
country = "key"
good = "key"
home_share = "mean"
absorption = "sum"
icio = "any"
[rules.econ_currencies]
country = "key"
currency = "const:ROW"
from = "const:"
to = "const:"
"#;

fn run(dir: &Path, config: &str) -> (Config, std::path::PathBuf, ceteris_pack::subset::Report) {
    let input = dir.join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let out = dir.join("out");
    let cfg = Config::parse(config).unwrap();
    let report = subset(&input, &cfg, &out).unwrap();
    (cfg, out, report)
}

fn col_f(t: &Table, name: &str) -> Vec<f64> {
    let i = t.names.iter().position(|n| n == name).unwrap();
    match &t.cols[i] {
        ceteris_pack::subset::Col::F(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

#[test]
fn geography_is_filtered_and_renumbered() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, report) = run(dir.path(), CONFIG);
    assert_eq!((report.provinces, report.countries), (4, 3));
    let t = |n: &str| read(&out.join(n)).unwrap();
    assert_eq!(t("provinces.arrow").rows(), 4);
    assert_eq!(t("countries.arrow").rows(), 3);
    // cells of province 0, 2 survive as 0, 2 -> new 0, 2; counties: only province 1 -> 1
    assert_eq!(t("cells.arrow").rows(), 2);
    assert_eq!(t("counties.arrow").rows(), 1);
    // nodes 0, 1, 2 and the sea node survive, plus the rest of world's province and port nodes;
    // edges 0-1, 1-2 and sea-2 survive, plus the port access and sea edges
    assert_eq!(t("nodes.arrow").rows(), 6);
    assert_eq!(t("edges.arrow").rows(), 5);
    assert_eq!(t("econ_provinces.arrow").rows(), 4);
    assert_eq!(t("econ_pops.arrow").rows(), 3);
    // gateway of country A at node 1, and the rest of world's at its port
    assert_eq!(t("gateways.arrow").rows(), 2);
}

#[test]
fn dropped_countries_aggregate_by_rule() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let c = read(&out.join("econ_countries.arrow")).unwrap();
    assert_eq!(c.rows(), 3);
    assert_eq!(col_f(&c, "gdp"), vec![10.0, 20.0, 40.0]); // sum
    let fd = col_f(&c, "fd_0");
    assert!((fd[2] - (0.2 * 30.0 + 0.6 * 10.0) / 40.0).abs() < 1e-12); // gdp-weighted
    // owners: kept owners keep their column, dropped owners (C, D) sum into ROW's column
    let owner_row = col_f(&c, "owner_2");
    assert!((owner_row[0] - 0.3).abs() < 1e-12); // host A: 0.1 + 0.2
    let io = read(&out.join("econ_io.arrow")).unwrap();
    assert!((col_f(&io, "a")[2] - (0.3 * 30.0 + 0.5 * 10.0) / 40.0).abs() < 1e-12);
    let tar = read(&out.join("econ_tariffs.arrow")).unwrap();
    assert_eq!(tar.rows(), 9);
    let hs = read(&out.join("econ_home_shares.arrow")).unwrap();
    assert_eq!(col_f(&hs, "absorption")[2], 3.0); // NaN skipped
    assert_eq!(col_f(&hs, "home_share")[2], 0.5);
}

fn col_s(t: &Table, name: &str) -> Vec<Option<String>> {
    match &t.cols[t.names.iter().position(|n| n == name).unwrap()] {
        ceteris_pack::subset::Col::S(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

/// Kept countries keep their currency periods; the rest of world gets one currency of its own
/// with open dates (ADR 0525), and a rule that is not a constant is refused.
#[test]
fn currencies_keep_periods_and_give_the_rest_of_world_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let c = read(&out.join("econ_currencies.arrow")).unwrap();
    let some = |v: &[Option<&str>]| v.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>();
    assert_eq!(
        col_s(&c, "country"),
        some(&[Some("A"), Some("A"), Some("B"), Some("ROW")])
    );
    assert_eq!(
        col_s(&c, "currency"),
        some(&[Some("AAA"), Some("EUR"), Some("EUR"), Some("ROW")])
    );
    assert_eq!(
        col_s(&c, "from"),
        some(&[None, Some("2002-01-01"), None, None])
    );
    assert_eq!(
        col_s(&c, "to"),
        some(&[Some("2002-01-01"), None, None, None])
    );
    let input = dir.path().join("in");
    let first = CONFIG.replace("currency = \"const:ROW\"", "currency = \"first\"");
    let err = subset(
        &input,
        &Config::parse(&first).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("econ_currencies"), "{err}");
}

/// The subset keeps the banks of the currencies its countries hold on 2000-01-01 and adds the
/// rest of world's, floating on Taylor (1993) from the uncovered start; a kept currency pegged
/// to a dropped one is refused (ADR 0682).
#[test]
fn monetary_keeps_held_currencies_and_adds_the_rest_of_worlds() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, out, _) = run(dir.path(), CONFIG);
    let m = read(&out.join("econ_monetary.arrow")).unwrap();
    let some = |v: &[Option<&str>]| v.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>();
    assert_eq!(
        col_s(&m, "currency"),
        some(&[Some("AAA"), Some("EUR"), Some("ROW")])
    );
    assert_eq!(col_s(&m, "anchor"), some(&[Some("EUR"), None, None]));
    assert_eq!(col_f(&m, "r_star"), vec![0.025, 0.02, 0.025]);
    assert_eq!(col_f(&m, "g"), vec![0.022, 0.018, 0.022]);
    assert_eq!(col_f(&m, "pi_star")[2], 0.02);
    assert_eq!((col_f(&m, "a_pi")[2], col_f(&m, "a_y")[2]), (0.5, 0.5));
    let input = dir.path().join("in");
    monetary(&input, Some("DDD"));
    let err = subset(&input, &cfg, &dir.path().join("o")).unwrap_err();
    assert!(err.contains("AAA pegs to DDD"), "{err}");
}

#[test]
fn subset_is_deterministic() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, out_a, ra) = run(a.path(), CONFIG);
    let (_, out_b, rb) = run(b.path(), CONFIG);
    assert_eq!(ra.tables, rb.tables);
    assert_eq!(
        std::fs::read(out_a.join("manifest.json")).unwrap(),
        std::fs::read(out_b.join("manifest.json")).unwrap()
    );
}

#[test]
fn manifest_excludes_share_alike_and_validation_sources() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("manifest.json")).unwrap()).unwrap();
    let kept: Vec<&str> = m["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["source"].as_str().unwrap())
        .collect();
    assert_eq!(kept, ["baci"]);
    assert_eq!(
        m["excluded_sources"],
        serde_json::json!(["epr-v1", "exiobase-3"])
    );
    // every table keeps its lineage less the excluded sources; one the subset adds takes the
    // whole input pack's (ADR 0213)
    let lineage = m["lineage"].as_object().unwrap();
    let tables = m["tables"].as_object().unwrap();
    assert_eq!(
        lineage.keys().collect::<Vec<_>>(),
        tables.keys().collect::<Vec<_>>()
    );
    assert!(
        lineage
            .values()
            .all(|ids| ids == &serde_json::json!(["baci"]))
    );
}

#[test]
fn missing_rule_and_cap_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let no_rule = CONFIG.replace("fd_0 = \"mean\"\n", "");
    let err = subset(
        &input,
        &Config::parse(&no_rule).unwrap(),
        &dir.path().join("o1"),
    )
    .unwrap_err();
    assert!(err.contains("fd_0"), "{err}");
    let (_, missing) = schema(&input, &Config::parse(&no_rule).unwrap()).unwrap();
    assert_eq!(missing, ["econ_countries.arrow.fd_0"]);
    let tiny = CONFIG.replace("cap_mb = 25", "cap_mb = 0");
    let err = subset(
        &input,
        &Config::parse(&tiny).unwrap(),
        &dir.path().join("o2"),
    )
    .unwrap_err();
    assert!(err.contains("cap"), "{err}");
}

#[test]
fn calibrated_pack_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    put(&input, "epsilon.arrow", vec![("x", f(&[1.0]))]);
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("epsilon.arrow"), "{err}");
}

fn col_u(t: &Table, name: &str) -> Vec<u32> {
    let i = t.names.iter().position(|n| n == name).unwrap();
    match &t.cols[i] {
        ceteris_pack::subset::Col::U32(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

#[test]
fn rest_of_world_is_one_pseudo_province_with_a_port() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let t = |n: &str| read(&out.join(n)).unwrap();
    // C and D's provinces sum into province 3; value added weights the centroid (3 : 12 on lon
    // 10 and 20), lat 0
    let e = t("econ_provinces.arrow");
    assert_eq!(col_f(&e, "population")[3], 9.0);
    assert_eq!(col_f(&e, "va_0")[3], 16.0);
    let p = t("provinces.arrow");
    let lon = col_f(&p, "lon")[3];
    assert!((10.0..20.0).contains(&lon) && lon > 15.0, "{lon}");
    assert_eq!(col_f(&p, "lat")[3], 0.0);
    // province node 3 (after the kept provinces), the old sea node at 4, the port last
    let n = t("nodes.arrow");
    assert_eq!(col_u(&n, "province")[3], 3);
    assert_eq!(col_u(&n, "province")[5], 3);
    let ed = t("edges.arrow");
    assert_eq!(col_u(&ed, "a")[3..], [3, 4]);
    assert_eq!(col_u(&ed, "b")[3..], [5, 5]);
    let g = t("gateways.arrow");
    assert_eq!(col_u(&g, "node")[1], 5);
    assert_eq!(col_u(&g, "country")[1], 2);
    assert_eq!(col_f(&g, "mass")[1], 1.0);
    assert_eq!(col_f(&t("econ_pops.arrow"), "population")[2], 9.0);
}

#[test]
fn row_members_lists_the_absorbed_countries_with_their_gdp() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let m = read(&out.join("row_members.arrow")).unwrap();
    let i = m.names.iter().position(|n| n == "code").unwrap();
    match &m.cols[i] {
        ceteris_pack::subset::Col::S(v) => {
            assert_eq!(v, &[Some("C".to_owned()), Some("D".to_owned())])
        }
        _ => panic!("code"),
    }
    assert_eq!(col_f(&m, "gdp"), vec![30.0, 10.0]);
}

/// A null in a text column (`price_level_basis` of a non-PWT economy) is read as null; a null
/// elsewhere is still refused.
#[test]
fn text_nulls_are_kept_and_other_nulls_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text: ArrayRef = Arc::new(StringArray::from(vec![Some("icp"), None]));
    put(dir.path(), "t.arrow", vec![("basis", text)]);
    let t = read(&dir.path().join("t.arrow")).unwrap();
    match &t.cols[0] {
        ceteris_pack::subset::Col::S(v) => assert_eq!(v, &[Some("icp".to_owned()), None]),
        _ => panic!("basis"),
    }
    let number: ArrayRef = Arc::new(Float64Array::from(vec![Some(1.0), None]));
    put(dir.path(), "n.arrow", vec![("x", number)]);
    assert!(
        read(&dir.path().join("n.arrow"))
            .unwrap_err()
            .ends_with("null value")
    );
}

#[test]
fn repeated_country_codes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    put(
        &input,
        "econ_countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "C"])),
            ("gdp", f(&[10.0, 20.0, 30.0, 10.0])),
            ("fd_0", f(&[0.5, 0.5, 0.2, 0.6])),
            ("owner_0", f(&[0.0, 0.1, 0.2, 0.3])),
            ("x_imputed", flags(&[false, false, true, false])),
            ("x_source", s(&["a", "b", "c", "d"])),
        ],
    );
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert_eq!(err, "country C appears twice in econ_countries");
}
