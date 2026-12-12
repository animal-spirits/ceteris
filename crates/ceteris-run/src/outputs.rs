//! Arrow outputs of the workbench, schema `workbench/v1` (`specs/workbench/SPEC.md`, Outputs).
//! [`TABLES`] lists every table and column; a test holds the Arrow schemas to it. The
//! observable tables of ADR 0087 are declared with no writer until their operators land.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, RecordBatch, StringArray, UInt32Array};
use arrow_ipc::writer::StreamWriter;
use arrow_schema::{ArrowError, DataType, Field, Schema};

use crate::effects::{self, Quantiles};

pub const VERSION: &str = "workbench/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Col {
    Text,
    Tick,
    Real,
}

impl Col {
    fn arrow(self) -> DataType {
        match self {
            Col::Text => DataType::Utf8,
            Col::Tick => DataType::UInt32,
            Col::Real => DataType::Float64,
        }
    }
}

/// Every table of the schema with its columns in order.
pub const TABLES: &[(&str, &[(&str, Col)])] = &[
    (
        "outcomes",
        &[
            ("branch", Col::Text),
            ("member", Col::Tick),
            ("tick", Col::Tick),
            ("outcome", Col::Text),
            ("value", Col::Real),
        ],
    ),
    (
        "effects",
        &[
            ("branch", Col::Text),
            ("baseline", Col::Text),
            ("outcome", Col::Text),
            ("tick", Col::Tick),
            ("mean", Col::Real),
            ("lo", Col::Real),
            ("hi", Col::Real),
            ("p05", Col::Real),
            ("p50", Col::Real),
            ("p95", Col::Real),
            ("sign_share", Col::Real),
        ],
    ),
    (
        "quantiles",
        &[
            ("branch", Col::Text),
            ("outcome", Col::Text),
            ("tick", Col::Tick),
            ("members", Col::Tick),
            ("p05", Col::Real),
            ("p50", Col::Real),
            ("p95", Col::Real),
        ],
    ),
    (
        "masks",
        &[
            ("branch", Col::Text),
            ("baseline", Col::Text),
            ("outcome", Col::Text),
            ("province", Col::Tick),
            ("tick", Col::Tick),
            ("mean", Col::Real),
            ("sign_share", Col::Real),
        ],
    ),
    (
        "channel_shares",
        &[
            ("branch", Col::Text),
            ("outcome", Col::Text),
            ("channel", Col::Text),
            ("share", Col::Real),
            ("lo", Col::Real),
            ("hi", Col::Real),
        ],
    ),
    (
        "reference_comparison",
        &[
            ("branch", Col::Text),
            ("baseline", Col::Text),
            ("outcome", Col::Text),
            ("horizon", Col::Text),
            ("month", Col::Tick),
            ("mean", Col::Real),
            ("lo", Col::Real),
            ("hi", Col::Real),
            ("reference", Col::Real),
            ("verdict", Col::Text),
        ],
    ),
    ("night_lights", OBSERVABLE),
    ("no2", OBSERVABLE),
    ("built_up", OBSERVABLE),
    ("shipping_density", SEA_OBSERVABLE),
    ("flaring", OBSERVABLE),
    ("greenness", OBSERVABLE),
];

/// Columns of each synthetic observable of ADR 0087: one value per province, member and tick.
const OBSERVABLE: &[(&str, Col)] = &[
    ("branch", Col::Text),
    ("member", Col::Tick),
    ("tick", Col::Tick),
    ("province", Col::Tick),
    ("value", Col::Real),
];

/// Columns of the shipping-density observable (ADR 0654): per sea zone, an index into the
/// pack's `sea_zones.arrow`, the tonne-km over the 12 ticks ending at `tick`.
const SEA_OBSERVABLE: &[(&str, Col)] = &[
    ("branch", Col::Text),
    ("member", Col::Tick),
    ("tick", Col::Tick),
    ("zone", Col::Tick),
    ("value", Col::Real),
];

/// The tables of ADR 0087's observables, in [`TABLES`]. Until their operators are fitted (P9)
/// only `shipping_density` has a writer, of the operator's input ([`shipping_density`]).
pub const OBSERVABLES: [&str; 6] = [
    "night_lights",
    "no2",
    "built_up",
    "shipping_density",
    "flaring",
    "greenness",
];

pub fn schema(table: &str) -> Option<Schema> {
    let (_, cols) = TABLES.iter().find(|(t, _)| *t == table)?;
    let fields: Vec<Field> = cols
        .iter()
        .map(|&(name, col)| Field::new(name, col.arrow(), false))
        .collect();
    Some(Schema::new(fields).with_metadata(BTreeMap::from([(
        "schema".to_string(),
        VERSION.to_string(),
    )])))
}

pub enum Column {
    Text(Vec<String>),
    Tick(Vec<u32>),
    Real(Vec<f64>),
}

/// A batch of `table` from columns given in the table's order.
pub fn batch(table: &str, columns: Vec<Column>) -> Result<RecordBatch, ArrowError> {
    let schema =
        schema(table).ok_or_else(|| ArrowError::SchemaError(format!("no table {table}")))?;
    let arrays: Vec<ArrayRef> = columns
        .into_iter()
        .map(|c| match c {
            Column::Text(v) => Arc::new(StringArray::from(v)) as ArrayRef,
            Column::Tick(v) => Arc::new(UInt32Array::from(v)),
            Column::Real(v) => Arc::new(Float64Array::from(v)),
        })
        .collect();
    RecordBatch::try_new(Arc::new(schema), arrays)
}

/// The batch as an Arrow IPC stream.
pub fn ipc(batch: &RecordBatch) -> Result<Vec<u8>, ArrowError> {
    let mut out = Vec::new();
    let mut w = StreamWriter::try_new(&mut out, &batch.schema())?;
    w.write(batch)?;
    w.finish()?;
    drop(w);
    Ok(out)
}

/// The `quantiles` table at `tick`: per (branch, outcome), its members' values.
pub fn quantiles(tick: u32, rows: &[(&str, &str, Vec<f64>)]) -> Result<RecordBatch, ArrowError> {
    let q: Vec<Quantiles> = rows.iter().map(|(_, _, v)| effects::quantiles(v)).collect();
    batch(
        "quantiles",
        vec![
            Column::Text(rows.iter().map(|r| r.0.to_string()).collect()),
            Column::Text(rows.iter().map(|r| r.1.to_string()).collect()),
            Column::Tick(vec![tick; rows.len()]),
            Column::Tick(rows.iter().map(|r| r.2.len() as u32).collect()),
            Column::Real(q.iter().map(|q| q.p05).collect()),
            Column::Real(q.iter().map(|q| q.p50).collect()),
            Column::Real(q.iter().map(|q| q.p95).collect()),
        ],
    )
}

/// The `shipping_density` table at `tick`: per branch and member, the tonne-km of each sea zone,
/// `[member][zone]`.
pub fn shipping_density(
    tick: u32,
    branches: &[(&str, Vec<Vec<f64>>)],
) -> Result<RecordBatch, ArrowError> {
    let (mut branch, mut member, mut zone, mut value) = (vec![], vec![], vec![], vec![]);
    for (b, members) in branches {
        for (k, zones) in members.iter().enumerate() {
            for (z, &v) in zones.iter().enumerate() {
                branch.push(b.to_string());
                member.push(k as u32);
                zone.push(z as u32);
                value.push(v);
            }
        }
    }
    let rows = branch.len();
    batch(
        "shipping_density",
        vec![
            Column::Text(branch),
            Column::Tick(member),
            Column::Tick(vec![tick; rows]),
            Column::Tick(zone),
            Column::Real(value),
        ],
    )
}

/// One per-province outcome of a pair: its name, then the branch's and the baseline's values as
/// `[member][province]`.
pub type ProvinceField<'a> = (&'a str, Vec<Vec<f64>>, Vec<Vec<f64>>);

/// The `masks` table at `tick` for `branch` against `baseline`: per outcome and province, the
/// mean paired difference and the share of members agreeing with its sign. `fields` holds per
/// outcome each branch's values as `[member][province]`, members paired by position. The sign
/// threshold is the reader's (a view setting); a province where a member has no finite value is
/// left out.
pub fn masks(
    (branch, baseline): (&str, &str),
    tick: u32,
    fields: &[ProvinceField],
) -> Result<RecordBatch, ArrowError> {
    let (mut outcome, mut province, mut mean, mut share) = (vec![], vec![], vec![], vec![]);
    for (name, b, a) in fields {
        for p in 0..b.first().map_or(0, Vec::len) {
            let (b, a): (Vec<f64>, Vec<f64>) = b.iter().zip(a).map(|(b, a)| (b[p], a[p])).unzip();
            if !b.iter().chain(&a).all(|x| x.is_finite()) {
                continue;
            }
            let d = effects::paired(&b, &a);
            outcome.push(name.to_string());
            province.push(p as u32);
            mean.push(effects::mean(&d));
            share.push(effects::sign_share(&d));
        }
    }
    let rows = outcome.len();
    batch(
        "masks",
        vec![
            Column::Text(vec![branch.to_string(); rows]),
            Column::Text(vec![baseline.to_string(); rows]),
            Column::Text(outcome),
            Column::Tick(province),
            Column::Tick(vec![tick; rows]),
            Column::Real(mean),
            Column::Real(share),
        ],
    )
}

#[cfg(test)]
mod tests {
    use arrow_ipc::reader::StreamReader;

    use super::*;

    #[test]
    fn schemas_match_the_listed_columns() {
        for &(table, cols) in TABLES {
            let s = schema(table).unwrap();
            assert_eq!(s.fields().len(), cols.len(), "{table}");
            for (f, &(name, col)) in s.fields().iter().zip(cols) {
                assert_eq!((f.name().as_str(), f.data_type()), (name, &col.arrow()));
            }
            assert_eq!(s.metadata()["schema"], VERSION);
        }
        assert!(schema("nope").is_none());
    }

    #[test]
    fn effects_round_trip_through_ipc() {
        let b = batch(
            "effects",
            vec![
                Column::Text(vec!["tariff".into()]),
                Column::Text(vec!["main".into()]),
                Column::Text(vec!["gdp".into()]),
                Column::Tick(vec![24]),
                Column::Real(vec![-0.5]),
                Column::Real(vec![-0.7]),
                Column::Real(vec![-0.3]),
                Column::Real(vec![-0.8]),
                Column::Real(vec![-0.5]),
                Column::Real(vec![-0.2]),
                Column::Real(vec![1.0]),
            ],
        )
        .unwrap();
        let bytes = ipc(&b).unwrap();
        let mut r = StreamReader::try_new(bytes.as_slice(), None).unwrap();
        assert_eq!(r.next().unwrap().unwrap(), b);
        assert_eq!(r.schema().metadata()["schema"], VERSION);
    }

    #[test]
    fn every_observable_of_adr_0087_has_a_province_or_sea_zone_table() {
        for t in OBSERVABLES {
            let s = schema(t).unwrap();
            // ADR 0654 keys shipping density by sea zone
            let key = if t == "shipping_density" {
                "zone"
            } else {
                "province"
            };
            assert!(s.field_with_name(key).is_ok(), "{t}");
            assert!(s.field_with_name("value").is_ok(), "{t}");
        }
    }

    #[test]
    fn shipping_density_has_a_row_per_branch_member_and_zone() {
        let b = shipping_density(
            24,
            &[
                ("tariff", vec![vec![1.0, 0.0], vec![2.0, 3.0]]),
                ("main", vec![vec![4.0, 5.0]]),
            ],
        )
        .unwrap();
        assert_eq!(b.num_rows(), 6);
        assert_eq!(real_of(&b, 4), [1.0, 0.0, 2.0, 3.0, 4.0, 5.0]);
    }

    #[test]
    fn quantiles_rows_carry_the_members_bands() {
        let b = quantiles(12, &[("tariff", "gdp", vec![3.0, 1.0, 2.0])]).unwrap();
        assert_eq!(b.num_rows(), 1);
        let q: Vec<f64> = (4..7).map(|i| real_of(&b, i)[0]).collect();
        let want = effects::quantiles(&[1.0, 2.0, 3.0]);
        assert_eq!(q, vec![want.p05, want.p50, want.p95]);
        assert_eq!(want.p50, 2.0);
        let members = b.column(3).as_any().downcast_ref::<UInt32Array>().unwrap();
        assert_eq!(members.value(0), 3);
    }

    #[test]
    fn masks_hold_the_sign_field_and_skip_undefined_provinces() {
        let branch = vec![vec![2.0, 1.0, f64::NAN], vec![3.0, -1.0, 1.0]];
        let baseline = vec![vec![1.0, 0.0, 0.0], vec![1.0, 0.0, 0.0]];
        let b = masks(("tariff", "main"), 6, &[("wage", branch, baseline)]).unwrap();
        assert_eq!(b.num_rows(), 2);
        assert_eq!(real_of(&b, 5), vec![1.5, 0.0]);
        assert_eq!(real_of(&b, 6), vec![1.0, 0.0]);
        let null = masks(
            ("a", "a"),
            0,
            &[("wage", vec![vec![1.0]; 3], vec![vec![1.0]; 3])],
        )
        .unwrap();
        assert_eq!(real_of(&null, 6), vec![0.0]);
    }

    fn real_of(b: &RecordBatch, i: usize) -> Vec<f64> {
        b.column(i)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap()
            .values()
            .to_vec()
    }

    #[test]
    fn a_batch_off_the_schema_is_refused() {
        assert!(batch("effects", vec![Column::Tick(vec![1])]).is_err());
        assert!(batch("nope", vec![]).is_err());
    }
}
