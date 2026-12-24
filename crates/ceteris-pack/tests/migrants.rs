//! `econ_migrants` on made-up sources with hand-worked values (RFC 0579).

mod common;

use std::collections::BTreeMap;

use ceteris_pack::cache::Cache;
use ceteris_pack::econ::migrants::{Inputs, Rows, columns, load, rows};
use ceteris_pack::read::migrants::{FLOWS, STOCKS};
use ceteris_pack::read::people::Observed;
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
        line(jp, ("Others", 2003.0), [85.0, 100.0]),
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

const MOVES: &str = "year0,orig,dest,sd_drop_neg,da_min_closed,da_pb_closed\n\
    1995,BRA,JPN,0,1,500\n\
    1995,SCG,JPN,0,1,250\n\
    1995,JPN,BRA,0,1,100\n\
    1995,BRA,SCG,0,1,50\n\
    1995,JPN,JPN,0,1,9999\n\
    1995,TWN,JPN,0,1,5\n\
    2000,BRA,JPN,0,1,7777\n";

fn sources(dir: &std::path::Path) -> Inputs {
    workbook(&dir.join(STOCKS));
    std::fs::write(dir.join(FLOWS), MOVES).unwrap();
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
    // the five years to 2000, a year of them; never the years after the origin
    assert_eq!(i.flows[&pair("BRA", "JPN")], 100.0);
    assert_eq!(i.flows.len(), 5);

    let cache = Cache::fixture(dir.path());
    let e = load(&cache, &iso(), 2005).unwrap_err();
    assert!(e.contains("no column for 2005"), "{e}");
    std::fs::remove_file(dir.path().join(FLOWS)).unwrap();
    assert_eq!(load(&cache, &iso(), 2000).unwrap(), None);
}

#[test]
fn pairs_are_pack_countries_and_a_missing_destination_admits_at_its_donors_rate() {
    let dir = tempfile::tempdir().unwrap();
    let (rows, report) = built(&sources(dir.path()));
    let at = |o, d| rows[&(o, d)];
    // Serbia's and Montenegro's emigrants are Yugoslavia's; those between them are not abroad
    assert_eq!((at(2, 1).stock, at(2, 1).flow), (60.0, 50.0));
    assert!(!rows.contains_key(&(2, 2)));
    assert_eq!((at(0, 1).stock, at(0, 1).flow), (300.0, 100.0));
    assert_eq!((at(0, 2).stock, at(0, 2).flow), (0.0, 10.0));
    // Andorra has no flows: Japan, the closest income, admits 150 of its 1500 residents a year,
    // so Andorra 3 of 30, by its own migrants' origins, 60 Brazilians to 20 Japanese
    let (b, j) = (at(0, 3), at(1, 3));
    assert!(
        (b.flow - 2.25).abs() < 1e-12 && (j.flow - 0.75).abs() < 1e-12,
        "{b:?} {j:?}"
    );
    assert!(b.imputed && j.imputed && !at(0, 1).imputed);
    assert!(report.contains("admissions of donors: AND;"), "{report}");
    assert!(report.contains("no pack country: TWN;"), "{report}");
    let c = columns(&rows);
    let names: Vec<&str> = c.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(
        names,
        ["origin", "destination", "stock", "flow", "flow_imputed"]
    );
}
