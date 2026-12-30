//! `econ_migrants` on made-up sources with hand-worked values (RFCs 0579 and 0689).

mod common;

use std::collections::BTreeMap;
use std::io::Write;

use ceteris_pack::cache::Cache;
use ceteris_pack::econ::migrants::{Inputs, Rows, columns, load, rows};
use ceteris_pack::read::migrants::STOCKS;
use ceteris_pack::read::people::Observed;
use ceteris_pack::read::wpp::INDICATORS;
use common::{V, write_rows};

fn iso() -> BTreeMap<i64, String> {
    [
        (76, "BRA"),
        (392, "JPN"),
        (688, "SRB"),
        (499, "MNE"),
        (20, "AND"),
    ]
    .map(|(m, c)| (m, c.to_owned()))
    .into()
}

/// The UN's layout: a title block, the header row, a World row, then pairs with both sexes,
/// males and females side by side.
fn workbook(path: &std::path::Path) {
    let names = "Region, development group, country or area of";
    let (to, from) = (format!("{names} destination"), format!("{names} origin"));
    let header = [
        "Index",
        &to,
        "Notes of destination",
        "Location code of destination",
        "Type of data of destination",
        &from,
        "Location code of origin",
        "1995",
        "2000",
        "1995",
        "2000",
    ];
    let line = |d: (&'static str, f64), o: (&'static str, f64), v: [f64; 2]| {
        let [then, now] = v;
        vec![
            V::N(1.0),
            V::T(d.0),
            V::T(".."),
            V::N(d.1),
            V::T("B"),
            V::T(o.0),
            V::N(o.1),
            V::N(then),
            V::N(now),
            V::N(then / 2.0),
            V::N(now / 2.0),
        ]
    };
    let (jp, br) = (("Japan", 392.0), ("Brazil", 76.0));
    let (rs, me) = (("Serbia", 688.0), ("Montenegro", 499.0));
    let mut body = vec![
        vec![V::T("United Nations")],
        header.iter().map(|h| V::T(h)).collect(),
        line(("World", 900.0), ("World", 900.0), [1e8, 1.5e8]),
        line(jp, ("World", 900.0), [200.0, 460.0]),
        line(jp, br, [100.0, 300.0]),
        line(jp, rs, [10.0, 40.0]),
        line(jp, me, [5.0, 20.0]),
        line(jp, ("Others", 2003.0), [100.0, 100.0]),
        line(rs, me, [500.0, 700.0]),
        line(("Andorra", 20.0), br, [30.0, 60.0]),
        line(("Andorra", 20.0), jp, [10.0, 20.0]),
        line(("Sark", 680.0), br, [1.0, 1.0]),
    ];
    // the helper heads columns by name; the names here are column letters
    let keys = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"];
    let sheet = body
        .drain(..)
        .map(|r| keys.into_iter().zip(r).collect())
        .collect();
    write_rows(
        path,
        &[
            ("Contents", vec![vec![("a", V::T("Table 1"))]]),
            ("Table 1", sheet),
        ],
    );
}

/// Births, deaths and persons in thousands, the same every year but for the persons of 2000. The people of a country who are not
/// known to be born abroad are its own.
fn prospects(dir: &std::path::Path) {
    let header = "LocID,ISO3_code,Time,TPopulation1July,Births,Deaths";
    let mut lines = vec![header.to_owned()];
    for (loc, code, persons, births) in [
        (76, "BRA", [1000.0, 999.8], 0.0),
        (392, "JPN", [1500.0, 1500.245], 0.0),
        (688, "SRB", [100.0, 100.17], 0.0),
        (499, "MNE", [50.0, 49.785], 0.0),
        (158, "TWN", [700.0, 710.0], 2.0),
        (900, "", [6000.0, 6500.0], 9.0),
    ] {
        for year in 1995..=2005 {
            let n = persons[usize::from(year >= 2000)];
            lines.push(format!("{loc},{code},{year},{n},{births},0"));
        }
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(lines.join("\n").as_bytes()).unwrap();
    std::fs::write(dir.join(INDICATORS), gz.finish().unwrap()).unwrap();
}

fn sources(dir: &std::path::Path) -> Inputs {
    workbook(&dir.join(STOCKS));
    prospects(dir);
    load(&Cache::fixture(dir), &iso(), 2000).unwrap().unwrap()
}

fn built(i: &Inputs) -> (Rows, String) {
    let countries = ["BRA", "JPN", "YUG", "AND"].map(|c| (c.to_owned(), c.to_owned()));
    let map = |v: &[(&str, f64)]| -> BTreeMap<String, f64> {
        v.iter().map(|(k, x)| ((*k).to_owned(), *x)).collect()
    };
    let obs = Observed {
        gdp_per_capita: map(&[
            ("BRA", 3700.0),
            ("JPN", 38000.0),
            ("SRB", 900.0),
            ("MNE", 1600.0),
            ("AND", 21000.0),
        ]),
        region: ["BRA", "JPN", "SRB", "MNE", "AND"]
            .map(|c| (c.to_owned(), "World".to_owned()))
            .into(),
        ..Observed::default()
    };
    let persons = map(&[
        ("BRA", 1000.0),
        ("JPN", 1500.0),
        ("YUG", 100.0),
        ("AND", 30.0),
    ]);
    rows(i, &countries, &BTreeMap::new(), &obs, &persons).unwrap()
}

#[test]
fn the_files_give_the_origin_years_stock_and_the_flow_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let i = sources(dir.path());
    let pair = |o: &str, d: &str| (o.to_owned(), d.to_owned());
    assert_eq!(i.stocks.persons[&pair("BRA", "JPN")], 300.0);
    assert_eq!(i.stocks.persons.len(), 6);
    assert_eq!(i.stocks.unknown["JPN"], 100.0);
    assert_eq!(i.stocks.unmatched.iter().collect::<Vec<_>>(), ["Sark"]);
    // The stocks of 1995 and 2000 differ by what moved and nobody was born or died. Of 1,000,100 born in Brazil 100 lived in Japan
    // and then 300: 200 moved at the least, and 300 of the million at home if they all chose anew.
    let near = |o: &str, d: &str, least: f64, free: f64| {
        let (got, want) = (i.moves.all[&pair(o, d)], 0.87 * least + 0.13 * free);
        assert!((got - want).abs() < 1e-3, "{o} to {d}: {got}, not {want}");
    };
    near("BRA", "JPN", 200.0, 1e6 * 300.0 / 1_000_100.0);
    near("JPN", "BRA", 0.0, 100.0 * 999_800.0 / 1_000_100.0);
    // Montenegro's in Serbia
    near("MNE", "SRB", 200.0, 50_000.0 * 700.0 / 50_505.0);
    assert!((i.moves.least - 445.0).abs() < 1e-3, "{}", i.moves.least);
    // Andorra has no population here and Taiwan no migrants
    let known = ["BRA", "JPN", "SRB", "MNE"].map(str::to_owned);
    assert!(
        i.moves
            .all
            .keys()
            .all(|(o, d)| known.contains(o) && known.contains(d))
    );

    let cache = Cache::fixture(dir.path());
    let e = load(&cache, &iso(), 2005).unwrap_err();
    assert!(e.contains("no column for 2005"), "{e}");
    std::fs::remove_file(dir.path().join(INDICATORS)).unwrap();
    assert_eq!(load(&cache, &iso(), 2000).unwrap(), None);
}

#[test]
fn pairs_are_pack_countries_and_a_missing_destination_admits_at_its_donors_rate() {
    let dir = tempfile::tempdir().unwrap();
    let (rows, report) = built(&sources(dir.path()));
    let at = |o, d| rows[&(o, d)];
    // Serbia's and Montenegro's emigrants are Yugoslavia's; those between them are not abroad
    let to_japan = 0.87 * 45.0 + 0.13 * (99_500.0 * 40.0 / 99_510.0 + 50_500.0 * 20.0 / 50_505.0);
    assert_eq!(at(2, 1).stock, 60.0);
    assert!(
        (at(2, 1).flow - to_japan / 5.0).abs() < 1e-3,
        "{:?}",
        at(2, 1)
    );
    assert!(!rows.contains_key(&(2, 2)) && !rows.contains_key(&(0, 2)));
    // Andorra has no moves: it admits as many of its 30 residents as Japan, the closest income, of its 1500, by its own
    // migrants' origins, 60 Brazilians to 20 Japanese
    let admitted = (at(0, 1).flow + at(2, 1).flow) * 30.0 / 1500.0;
    let (b, j) = (at(0, 3), at(1, 3));
    assert!(
        (b.flow - 0.75 * admitted).abs() < 1e-9 && (j.flow - 0.25 * admitted).abs() < 1e-9,
        "{b:?} {j:?}"
    );
    assert!(b.imputed && j.imputed && !at(0, 1).imputed);
    assert!(report.contains("admissions of donors: AND;"), "{report}");
    assert!(report.contains("no pack country: ;"), "{report}");
    let c = columns(&rows);
    let names: Vec<&str> = c.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(
        names,
        ["origin", "destination", "stock", "flow", "flow_imputed"]
    );
}
