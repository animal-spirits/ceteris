//! Natural Earth's disputed-areas layer against `disputed_2000.toml` (ADR 0222).

mod common;

use std::collections::BTreeMap;

use ceteris_pack::geo::disputed::{self, DBF, SHP};
use ceteris_pack::web::Written;
use common::cached;

#[test]
fn every_natural_earth_disputed_feature_is_an_area_or_excluded() {
    let (Some(_), Some(_)) = (cached(SHP), cached(DBF)) else {
        return;
    };
    let table = disputed::table(2000).unwrap();
    let n = table.areas.len();
    let areas = disputed::areas(
        &ceteris_pack::cache::Cache::workspace(&ceteris_pack::sources::workspace_root()).unwrap(),
        table,
    )
    .unwrap();
    assert_eq!(areas.len(), n);
    assert!(areas.iter().all(|a| !a.geom.0.is_empty()));
    let polygons: Vec<_> = areas.into_iter().map(|a| a.geom).collect();
    let web = tempfile::tempdir().unwrap();
    let mut written = Written {
        tables: BTreeMap::new(),
        fills: BTreeMap::new(),
    };
    written.fill(web.path(), "disputed", &polygons).unwrap();
    assert!(written.tables.contains_key("web/disputed.fill"));
}
