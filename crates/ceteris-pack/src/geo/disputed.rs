//! Disputed areas at the origin (ADR 0222): Natural Earth's disputed-areas layer joined to
//! `disputed_Y.toml` for origin year Y (ADR 0811), which gives each feature its holder and
//! claimants at the origin or excludes it.

use crate::cache::Cache;
use std::collections::{BTreeMap, BTreeSet};

use geo::{Geometry, MultiPolygon};
use toml::{Table as Toml, Value};

use crate::geo::{provinces, sphere};
use crate::read::natural_earth::{Dbf, parse_shapes};
use crate::sources::{dated_config, workspace_root};

/// The stem of the config file under `config/`, dated by the origin year.
pub const STEM: &str = "disputed";
/// Natural Earth's disputed-areas shapes, in the source cache.
pub const SHP: &str = "ne_10m_admin_0_disputed_areas.shp";
/// Their attributes.
pub const DBF: &str = "ne_10m_admin_0_disputed_areas.dbf";
/// The kinds an area may have; claimants are listed for the first three.
pub const KINDS: [&str; 6] = [
    "claim",
    "self-administered",
    "undemarcated",
    "buffer",
    "lease",
    "unclaimed",
];

/// One area's situation on 1 January of the origin year.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Natural Earth BRK_A3.
    pub id: String,
    /// The area's name.
    pub name: String,
    /// One of [`KINDS`].
    pub kind: String,
    /// Who held the area; "none" where nobody did.
    pub held_by: String,
    /// Every other party with a claim.
    pub claimed_by: Vec<String>,
    /// The situation on 1 January of the origin year, in a sentence or two.
    pub at_origin: String,
}

const FIELDS: [&str; 5] = ["name", "kind", "held_by", "claimed_by", "at_origin"];

fn entry(id: &str, v: &Value) -> Result<Entry, String> {
    let t = v.as_table().ok_or("not a table")?;
    if let Some(k) = t.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(format!("unknown field {k}"));
    }
    let text = |k: &str| {
        t.get(k)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or(format!("no text {k}"))
    };
    let claimed_by = t
        .get("claimed_by")
        .and_then(Value::as_array)
        .ok_or("no list claimed_by")?
        .iter()
        .map(|c| {
            c.as_str()
                .map(str::to_owned)
                .ok_or("claimed_by holds a non-text")
        })
        .collect::<Result<_, _>>()?;
    Ok(Entry {
        id: id.to_owned(),
        name: text("name")?,
        kind: text("kind")?,
        held_by: text("held_by")?,
        claimed_by,
        at_origin: text("at_origin")?,
    })
}

/// The areas, by Natural Earth BRK_A3, and the features left out with their reasons.
#[derive(Debug)]
pub struct Table {
    /// The areas.
    pub areas: Vec<Entry>,
    /// Features left out, by BRK_A3, with the reason.
    pub excluded: BTreeMap<String, String>,
}

/// The table in `text`, in the config file's format.
pub fn parse(text: &str) -> Result<Table, String> {
    let file: Toml = text.parse().map_err(|e| format!("{STEM}: {e}"))?;
    if let Some(k) = file
        .keys()
        .find(|k| !["area", "excluded"].contains(&k.as_str()))
    {
        return Err(format!("{STEM}: unknown table {k}"));
    }
    let section = |k: &str| {
        file.get(k)
            .and_then(Value::as_table)
            .ok_or(format!("{STEM}: no table {k}"))
    };
    let excluded: BTreeMap<String, String> = section("excluded")?
        .iter()
        .map(|(id, why)| {
            why.as_str()
                .map(|w| (id.clone(), w.to_owned()))
                .ok_or(format!("{STEM}: excluded {id} is not text"))
        })
        .collect::<Result<_, _>>()?;
    let mut names = BTreeSet::new();
    let mut areas = Vec::new();
    for (id, v) in section("area")? {
        let fail = |what: &str| Err(format!("{STEM}: area {id}: {what}"));
        let e = match entry(id, v) {
            Ok(e) => e,
            Err(what) => return fail(&what),
        };
        if excluded.contains_key(id) {
            return fail("also excluded");
        }
        if !KINDS.contains(&e.kind.as_str()) {
            return fail(&format!("kind {:?} is not one of {KINDS:?}", e.kind));
        }
        let claimed = !e.claimed_by.is_empty();
        if KINDS[..3].contains(&e.kind.as_str()) != claimed && e.kind != "lease" {
            return fail("claimants are listed for claim, self-administered and undemarcated only");
        }
        if e.kind == "unclaimed" && e.held_by != "none" {
            return fail("an unclaimed area is held by none");
        }
        if [&e.name, &e.held_by, &e.at_origin]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return fail("empty name, held_by or at_origin");
        }
        if e.claimed_by.contains(&e.held_by) {
            return fail("held by a claimant");
        }
        if !names.insert(e.name.clone()) {
            return fail(&format!("name {:?} used twice", e.name));
        }
        areas.push(e);
    }
    Ok(Table { areas, excluded })
}

/// The table in the repository's config file for origin `year`.
pub fn table(year: i64) -> Result<Table, String> {
    parse(&dated_config(&workspace_root(), STEM, year)?)
}

/// An area with its shape.
pub struct Area {
    /// Its situation at the origin.
    pub entry: Entry,
    /// Its Natural Earth outline.
    pub geom: MultiPolygon,
}

/// The areas of `table` with their Natural Earth shapes from the cache, largest first, so a
/// smaller area drawn inside a larger one stays on top.
pub fn areas(cache: &Cache, table: Table) -> Result<Vec<Area>, String> {
    let read = |name: &str| {
        let path = cache.open(name)?;
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let dbf = Dbf::parse(&read(DBF)?).map_err(|e| format!("{DBF}: {e}"))?;
    let shapes = parse_shapes(&read(SHP)?).map_err(|e| format!("{SHP}: {e}"))?;
    let ids: Vec<_> = dbf.select(["BRK_A3"])?.into_iter().map(|[id]| id).collect();
    join(&ids, shapes, table)
}

fn join(
    ids: &[Option<&str>],
    shapes: Vec<Option<Geometry>>,
    table: Table,
) -> Result<Vec<Area>, String> {
    if ids.len() != shapes.len() {
        return Err(format!(
            "{DBF}: {} rows, {} shapes",
            ids.len(),
            shapes.len()
        ));
    }
    let mut by_id = BTreeMap::new();
    for (id, shape) in ids.iter().zip(shapes) {
        let id = id.ok_or(format!("{DBF}: a row without BRK_A3"))?;
        let geom = shape.ok_or(format!("{SHP}: {id} has no shape"))?;
        if !table.excluded.contains_key(id) && !table.areas.iter().any(|a| a.id == id) {
            return Err(format!("{STEM}: Natural Earth feature {id} is not listed"));
        }
        if by_id
            .insert(id.to_owned(), provinces::parts(&geom))
            .is_some()
        {
            return Err(format!("{DBF}: {id} twice"));
        }
    }
    let mut out = Vec::new();
    for entry in table.areas {
        let geom = by_id
            .remove(&entry.id)
            .ok_or(format!("{STEM}: {} is not in {DBF}", entry.id))?;
        out.push((sphere::area_km2(&geom), Area { entry, geom }));
    }
    if let Some(id) = table.excluded.keys().find(|id| !by_id.contains_key(*id)) {
        return Err(format!("{STEM}: excluded {id} is not in {DBF}"));
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.entry.id.cmp(&b.1.entry.id)));
    Ok(out.into_iter().map(|(_, a)| a).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(fields: &str) -> String {
        format!("[area.B01]\n{fields}\n[excluded]\nB02 = \"later\"\n")
    }

    const OK: &str = "name = \"A\"\nkind = \"claim\"\nheld_by = \"X\"\nclaimed_by = [\"Y\"]\nat_origin = \"Held by X.\"";

    #[test]
    fn the_committed_table_is_valid_and_every_area_says_who_held_it() {
        let t = table(2000).unwrap();
        assert!(t.areas.len() >= 90, "{}", t.areas.len());
        for a in &t.areas {
            assert!(a.at_origin.ends_with('.'), "{}", a.id);
        }
    }

    /// Each origin lists every feature of the 2000 table once (#226, #1573): Kosovo is under UN
    /// administration at 2005 and governs itself at 2010, Serbia claiming it; Russia holds
    /// Crimea at 2019 and 2022, Ukraine claiming it (RFC 0534).
    #[test]
    fn every_later_table_lists_the_same_features_as_2000() {
        let ids = |t: &Table| -> BTreeSet<String> {
            t.areas
                .iter()
                .map(|a| a.id.clone())
                .chain(t.excluded.keys().cloned())
                .collect()
        };
        let base = table(2000).unwrap();
        let kosovo = |t: &Table| t.areas.iter().find(|a| a.id == "B57").unwrap().clone();
        for year in [2005, 2010, 2019, 2022] {
            let t = table(year).unwrap();
            assert_eq!(ids(&t), ids(&base), "{year}");
            assert!(t.areas.iter().all(|a| a.at_origin.ends_with('.')), "{year}");
        }
        let k = kosovo(&table(2005).unwrap());
        assert_eq!(
            (k.kind.as_str(), k.claimed_by),
            ("claim", vec!["Serbia and Montenegro".into()])
        );
        let k = kosovo(&table(2010).unwrap());
        assert_eq!(
            (k.kind.as_str(), k.held_by.as_str(), k.claimed_by),
            ("self-administered", "Kosovo", vec!["Serbia".into()])
        );
        for year in [2019, 2022] {
            let t = table(year).unwrap();
            let crimea = t.areas.iter().find(|a| a.id == "B89").unwrap();
            assert_eq!(
                (crimea.held_by.as_str(), crimea.claimed_by.clone()),
                ("Russia", vec!["Ukraine".into()]),
                "{year}"
            );
            assert!(!t.excluded.contains_key("B89"), "{year}");
        }
    }

    #[test]
    fn a_claim_needs_a_claimant_and_a_buffer_has_none() {
        assert!(parse(&area(OK)).is_ok());
        assert!(parse(&area(&OK.replace("[\"Y\"]", "[]"))).is_err());
        let buffer = OK.replace("\"claim\"", "\"buffer\"");
        assert!(parse(&area(&buffer)).is_err());
        assert!(parse(&area(&buffer.replace("[\"Y\"]", "[]"))).is_ok());
        let lease = OK.replace("\"claim\"", "\"lease\"");
        assert!(parse(&area(&lease)).is_ok());
    }

    fn square(x: f64, size: f64) -> Option<Geometry> {
        let rect = geo::Rect::new((x, 0.0), (x + size, size));
        Some(Geometry::Polygon(rect.to_polygon()))
    }

    fn two() -> Table {
        let text = area(OK) + "[area.B03]\n" + &OK.replace("\"A\"", "\"C\"");
        parse(&text).unwrap()
    }

    #[test]
    fn areas_join_their_shapes_largest_first() {
        let ids = [Some("B01"), Some("B02"), Some("B03")];
        let out = join(
            &ids,
            vec![square(0.0, 1.0), square(5.0, 1.0), square(9.0, 2.0)],
            two(),
        )
        .unwrap();
        let order: Vec<_> = out.iter().map(|a| a.entry.id.as_str()).collect();
        assert_eq!(order, ["B03", "B01"]);
        assert_eq!(out[1].geom.0.len(), 1);
    }

    #[test]
    fn every_feature_is_listed_once_and_every_listing_has_a_feature() {
        let shapes = || vec![square(0.0, 1.0), square(5.0, 1.0), square(9.0, 2.0)];
        assert!(join(&[Some("B01"), Some("B02"), Some("B04")], shapes(), two()).is_err());
        assert!(join(&[Some("B01"), Some("B01"), Some("B03")], shapes(), two()).is_err());
        assert!(join(&[Some("B01"), Some("B02")], shapes()[..2].to_vec(), two()).is_err());
        let no_shape = vec![square(0.0, 1.0), None, square(9.0, 2.0)];
        assert!(join(&[Some("B01"), Some("B02"), Some("B03")], no_shape, two()).is_err());
    }

    #[test]
    fn bad_rows_fail() {
        assert!(parse(&area(&OK.replace("\"claim\"", "\"war\""))).is_err());
        assert!(parse(&area(&OK.replace("[\"Y\"]", "[\"X\"]"))).is_err());
        assert!(parse(&area(&format!("{OK}\nnote = \"x\""))).is_err());
        let unclaimed = OK
            .replace("\"claim\"", "\"unclaimed\"")
            .replace("[\"Y\"]", "[]");
        assert!(parse(&area(&unclaimed)).is_err());
        assert!(parse(&area(&unclaimed.replace("\"X\"", "\"none\""))).is_ok());
        let twice = area(OK).replace("B02 = \"later\"", "B01 = \"later\"");
        assert!(parse(&twice).is_err());
    }
}
