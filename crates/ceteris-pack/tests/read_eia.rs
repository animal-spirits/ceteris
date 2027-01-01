//! Reader of the EIA International Energy Statistics bulk file.

mod common;

use ceteris_pack::read::eia::{Flow, Fuel, read_intl};
use common::{approx, write_zip};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

fn row(id: &str, data: &str) -> String {
    format!("{{\"series_id\":\"INTL.{id}.A\",\"data\":{data}}}\n")
}

#[test]
fn read_intl_keeps_country_mtoe_series_for_the_latest_year() {
    let dir = tempfile::tempdir().unwrap();
    let text = [
        row(
            "7-1-CHN-MTOE",
            "[[\"2001\",900.0],[\"2000\",800.5],[\"1999\",1.0]]",
        ),
        row("57-1-SAU-MTOE", "[[\"2000\",400.0]]"),
        row("5-2-SAU-MTOE", "[[\"2003\",1.0],[\"1998\",99.0]]"),
        row("26-2-DEU-MTOE", "[[\"2000\",70.0]]"),
        row("7-1-WLD-MTOE", "[[\"2000\",1.0]]"),
        row("7-1-CHN+IND-MTOE", "[[\"2000\",1.0]]"),
        row("7-1-CHN-QBTU", "[[\"2000\",1.0]]"),
        row("55-1-SAU-MTOE", "[[\"2000\",1.0]]"),
        row("57-1-NOR-MTOE", "[[\"1990\",1.0]]"),
    ]
    .concat();
    let path = write_zip(&dir.path().join("INTL.zip"), &[("INTL.txt", &text)]);
    let got = read_intl(&path, ORIGIN).unwrap();
    assert_eq!(got.len(), 4);
    assert!(approx(
        got[&("CHN".into(), Fuel::Coal, Flow::Production)],
        800.5,
        1e-12
    ));
    assert!(approx(
        got[&("SAU".into(), Fuel::Oil, Flow::Production)],
        400.0,
        1e-12
    ));
    assert!(approx(
        got[&("SAU".into(), Fuel::Oil, Flow::Use)],
        99.0,
        1e-12
    ));
    assert!(approx(
        got[&("DEU".into(), Fuel::Gas, Flow::Use)],
        70.0,
        1e-12
    ));
}

#[test]
fn read_intl_reads_the_cached_file_when_present() {
    let Some(pack) = std::env::var_os("CETERIS_INTL") else {
        return;
    };
    let got = read_intl(std::path::Path::new(&pack), ORIGIN).unwrap();
    let usa_coal = got[&("USA".into(), Fuel::Coal, Flow::Production)];
    assert!((400.0..700.0).contains(&usa_coal), "{usa_coal}");
}
