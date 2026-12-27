//! The block map as calibration tables (ADR 0597; calibration format 13): the terms of each
//! coupled block that do not depend on the parameters its limits are measured at
//! ([`Map`]), one table per kind of term, each row keyed by its block and in block order, a
//! term's place within its block the order of its rows.
//!
//! | file | columns |
//! |---|---|
//! | `econ_calib_block_cells` | block u32, cell u32 (P, G) good-major, revenue, response, within, across f64 |
//! | `econ_calib_block_consumer` | block u32, cell u32 (P, G) good-major, place u32 |
//! | `econ_calib_block_demand` | block u32, i u32, j u32, elasticity f64 |
//! | `econ_calib_block_enterprises` | block u32, owns bool, own u32, own_share, eps f64, province u32, wage, labour f64 |
//! | `econ_calib_block_slots` | block u32, hold f64 |
//! | `econ_calib_block_inputs` | block u32, enterprise u32, place u32, v, cost, spend f64 |
//! | `econ_calib_block_routes` | block u32, slot u32, cell u32, a, u, lead f64 |
//! | `econ_calib_block_provinces` | block u32, employed, bill f64 |
//! | `econ_calib_block_households` | block u32, province u32, place u32, wage, pool, spend f64 |
//! | `econ_calib_block_household_prices` | block u32, household u32, place u32, change f64 |
//! | `econ_calib_block_stored` | block u32, cell u32, rho, delta, cover, pull, psi, gain f64, re bool, re_demand, re_supply, re_stock, re_normal, re_gain f64 |
//! | `econ_calib_block_index` | block u32, place u32, share f64 |
//!
//! `own` and `own_share` are 0 where `owns` is false, and the `re_` columns where `re` is.

use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, RecordBatch, UInt32Array};
use ceteris_geo::pack::{PackError, bools, f64s, u32s};
use ceteris_trade::ReLoop;

use ceteris_econ::block::{
    Block, Enterprise, Household, Input, Map, Province, Route, Stored, Wage,
};

/// The tables' file names, without `.arrow`.
pub const TABLES: [&str; 12] = [
    "econ_calib_block_cells",
    "econ_calib_block_consumer",
    "econ_calib_block_demand",
    "econ_calib_block_enterprises",
    "econ_calib_block_slots",
    "econ_calib_block_inputs",
    "econ_calib_block_routes",
    "econ_calib_block_provinces",
    "econ_calib_block_households",
    "econ_calib_block_household_prices",
    "econ_calib_block_stored",
    "econ_calib_block_index",
];

/// One table's columns, named.
pub type Columns = Vec<(String, ArrayRef)>;

/// Columns of one table, built row by row.
struct Table {
    names: Vec<&'static str>,
    u32s: Vec<Vec<u32>>,
    f64s: Vec<Vec<f64>>,
    bools: Vec<Vec<bool>>,
    kinds: Vec<Kind>,
}

#[derive(Clone, Copy)]
enum Kind {
    U32(usize),
    F64(usize),
    Bool(usize),
}

/// A value of a row.
enum V {
    U(usize),
    F(f64),
    B(bool),
}

impl Table {
    fn new(columns: &[(&'static str, char)]) -> Table {
        let mut t = Table {
            names: Vec::new(),
            u32s: Vec::new(),
            f64s: Vec::new(),
            bools: Vec::new(),
            kinds: Vec::new(),
        };
        for &(name, kind) in std::iter::once(&("block", 'u')).chain(columns) {
            t.names.push(name);
            t.kinds.push(match kind {
                'u' => {
                    t.u32s.push(Vec::new());
                    Kind::U32(t.u32s.len() - 1)
                }
                'f' => {
                    t.f64s.push(Vec::new());
                    Kind::F64(t.f64s.len() - 1)
                }
                _ => {
                    t.bools.push(Vec::new());
                    Kind::Bool(t.bools.len() - 1)
                }
            });
        }
        t
    }

    fn row(&mut self, block: usize, values: &[V]) {
        assert_eq!(values.len() + 1, self.kinds.len());
        for (kind, v) in self
            .kinds
            .clone()
            .iter()
            .zip(std::iter::once(&V::U(block)).chain(values))
        {
            match (*kind, v) {
                (Kind::U32(c), &V::U(x)) => {
                    self.u32s[c].push(u32::try_from(x).expect("index fits u32"));
                }
                (Kind::F64(c), &V::F(x)) => self.f64s[c].push(x),
                (Kind::Bool(c), &V::B(x)) => self.bools[c].push(x),
                _ => unreachable!("a value of another type than its column"),
            }
        }
    }

    fn columns(self) -> Columns {
        let mut u32s = self.u32s.into_iter().map(Some).collect::<Vec<_>>();
        let mut f64s = self.f64s.into_iter().map(Some).collect::<Vec<_>>();
        let mut bools = self.bools.into_iter().map(Some).collect::<Vec<_>>();
        self.names
            .into_iter()
            .zip(self.kinds)
            .map(|(name, kind)| {
                let a: ArrayRef = match kind {
                    Kind::U32(c) => Arc::new(UInt32Array::from(u32s[c].take().unwrap())),
                    Kind::F64(c) => Arc::new(Float64Array::from(f64s[c].take().unwrap())),
                    Kind::Bool(c) => Arc::new(BooleanArray::from(bools[c].take().unwrap())),
                };
                (name.to_owned(), a)
            })
            .collect()
    }
}

/// The tables of `maps`, in the order of [`TABLES`].
pub fn encode(maps: &[Map]) -> Vec<Columns> {
    use V::{B, F, U};
    let mut cells = Table::new(&[
        ("cell", 'u'),
        ("revenue", 'f'),
        ("response", 'f'),
        ("within", 'f'),
        ("across", 'f'),
    ]);
    let mut consumer = Table::new(&[("cell", 'u'), ("place", 'u')]);
    let mut demand = Table::new(&[("i", 'u'), ("j", 'u'), ("elasticity", 'f')]);
    let mut enterprises = Table::new(&[
        ("owns", 'b'),
        ("own", 'u'),
        ("own_share", 'f'),
        ("eps", 'f'),
        ("province", 'u'),
        ("wage", 'f'),
        ("labour", 'f'),
    ]);
    let mut slots = Table::new(&[("hold", 'f')]);
    let mut inputs = Table::new(&[
        ("enterprise", 'u'),
        ("place", 'u'),
        ("v", 'f'),
        ("cost", 'f'),
        ("spend", 'f'),
    ]);
    let mut routes = Table::new(&[
        ("slot", 'u'),
        ("cell", 'u'),
        ("a", 'f'),
        ("u", 'f'),
        ("lead", 'f'),
    ]);
    let mut provinces = Table::new(&[("employed", 'f'), ("bill", 'f')]);
    let mut households = Table::new(&[
        ("province", 'u'),
        ("place", 'u'),
        ("wage", 'f'),
        ("pool", 'f'),
        ("spend", 'f'),
    ]);
    let mut prices = Table::new(&[("household", 'u'), ("place", 'u'), ("change", 'f')]);
    let mut stored = Table::new(&[
        ("cell", 'u'),
        ("rho", 'f'),
        ("delta", 'f'),
        ("cover", 'f'),
        ("pull", 'f'),
        ("psi", 'f'),
        ("gain", 'f'),
        ("re", 'b'),
        ("re_demand", 'f'),
        ("re_supply", 'f'),
        ("re_stock", 'f'),
        ("re_normal", 'f'),
        ("re_gain", 'f'),
    ]);
    let mut index = Table::new(&[("place", 'u'), ("share", 'f')]);
    for (b, map) in maps.iter().enumerate() {
        let k = &map.block;
        for (c, &cell) in map.cells.iter().enumerate() {
            let row = [
                U(cell),
                F(k.revenue[c]),
                F(k.response[c]),
                F(map.within[c]),
                F(map.across[c]),
            ];
            cells.row(b, &row);
        }
        for &(cell, place) in &k.consumer {
            consumer.row(b, &[U(cell), U(place)]);
        }
        for &(i, j, e) in &k.demand {
            demand.row(b, &[U(i), U(j), F(e)]);
        }
        for e in &k.enterprises {
            let (own, share) = e.own.unwrap_or((0, 0.0));
            let row = [
                B(e.own.is_some()),
                U(own),
                F(share),
                F(e.eps),
                U(e.province),
                F(e.wage),
                F(e.labour),
            ];
            enterprises.row(b, &row);
        }
        for &h in &k.hold {
            slots.row(b, &[F(h)]);
        }
        for i in &k.inputs {
            let row = [U(i.enterprise), U(i.place), F(i.v), F(i.cost), F(i.spend)];
            inputs.row(b, &row);
        }
        for r in &k.routes {
            routes.row(b, &[U(r.slot), U(r.cell), F(r.a), F(r.u), F(r.lead)]);
        }
        for p in &k.provinces {
            provinces.row(b, &[F(p.employed), F(p.bill)]);
        }
        for (h, hh) in k.households.iter().enumerate() {
            let row = [
                U(hh.province),
                U(hh.place),
                F(hh.wage),
                F(hh.pool),
                F(hh.spend),
            ];
            households.row(b, &row);
            for &(place, change) in &hh.prices {
                prices.row(b, &[U(h), U(place), F(change)]);
            }
        }
        for s in &k.stored {
            let re = s.re.unwrap_or(ReLoop {
                demand: 0.0,
                supply: 0.0,
                stock: 0.0,
                normal: 0.0,
                gain: 0.0,
            });
            let row = [
                U(s.cell),
                F(s.rho),
                F(s.delta),
                F(s.cover),
                F(s.pull),
                F(s.psi),
                F(s.gain),
                B(s.re.is_some()),
                F(re.demand),
                F(re.supply),
                F(re.stock),
                F(re.normal),
                F(re.gain),
            ];
            stored.row(b, &row);
        }
        for &(place, share) in &map.index {
            index.row(b, &[U(place), F(share)]);
        }
    }
    [
        cells,
        consumer,
        demand,
        enterprises,
        slots,
        inputs,
        routes,
        provinces,
        households,
        prices,
        stored,
        index,
    ]
    .into_iter()
    .map(Table::columns)
    .collect()
}

fn err(msg: impl Into<String>) -> PackError {
    PackError(msg.into())
}

/// The rows of each of `n` blocks of a table, which must be in block order.
fn by_block(
    t: &RecordBatch,
    name: &str,
    n: usize,
) -> Result<Vec<std::ops::Range<usize>>, PackError> {
    let block = u32s(t, "block")?;
    let mut out = vec![0..0; n];
    let mut start = 0;
    for r in 1..=block.len() {
        if r == block.len() || block[r] != block[start] {
            let b = block[start] as usize;
            if b >= n || (start > 0 && block[start - 1] >= block[start]) {
                return Err(err(format!(
                    "{name}.arrow: rows are not in block order of {n} blocks"
                )));
            }
            out[b] = start..r;
            start = r;
        }
    }
    Ok(out)
}

fn usizes(t: &RecordBatch, name: &str) -> Result<Vec<usize>, PackError> {
    Ok(u32s(t, name)?.into_iter().map(|x| x as usize).collect())
}

/// The block map of the tables `read` returns by name (without `.arrow`), each checked against
/// the shape of its block: every cell, slot, enterprise, province, household and place index
/// within its block.
pub fn decode(
    read: impl Fn(&str) -> Result<RecordBatch, PackError>,
) -> Result<Vec<Map>, PackError> {
    let t: Vec<RecordBatch> = TABLES
        .iter()
        .map(|name| read(name))
        .collect::<Result<_, _>>()?;
    let [
        cells,
        consumer,
        demand,
        enterprises,
        slots,
        inputs,
        routes,
        provinces,
        households,
        prices,
        stored,
        index,
    ] = &t[..]
    else {
        unreachable!("twelve tables")
    };
    let block = u32s(cells, "block")?;
    // Count actual cell groups before allocating ranges for any table.
    let mut n = 0;
    for group in block.chunk_by(|a, b| a == b) {
        if usize::try_from(group[0]) != Ok(n) {
            return Err(err(format!(
                "{}.arrow: expected cell rows for block {n}, found block {}",
                TABLES[0], group[0]
            )));
        }
        n += 1;
    }
    let rows = |i: usize| by_block(&t[i], TABLES[i], n);
    let (r_cells, r_consumer, r_demand, r_ent, r_slots, r_inputs) =
        (rows(0)?, rows(1)?, rows(2)?, rows(3)?, rows(4)?, rows(5)?);
    let (r_routes, r_provinces, r_hh, r_prices, r_stored, r_index) =
        (rows(6)?, rows(7)?, rows(8)?, rows(9)?, rows(10)?, rows(11)?);

    let cell = usizes(cells, "cell")?;
    let (revenue, response) = (f64s(cells, "revenue")?, f64s(cells, "response")?);
    let (within, across) = (f64s(cells, "within")?, f64s(cells, "across")?);
    let (con_cell, con_place) = (usizes(consumer, "cell")?, usizes(consumer, "place")?);
    let (dem_i, dem_j, dem_e) = (
        usizes(demand, "i")?,
        usizes(demand, "j")?,
        f64s(demand, "elasticity")?,
    );
    let (owns, own, own_share) = (
        bools(enterprises, "owns")?,
        usizes(enterprises, "own")?,
        f64s(enterprises, "own_share")?,
    );
    let (eps, ent_province, ent_wage, labour) = (
        f64s(enterprises, "eps")?,
        usizes(enterprises, "province")?,
        f64s(enterprises, "wage")?,
        f64s(enterprises, "labour")?,
    );
    let hold = f64s(slots, "hold")?;
    let (in_ent, in_place) = (usizes(inputs, "enterprise")?, usizes(inputs, "place")?);
    let (in_v, in_cost, in_spend) = (
        f64s(inputs, "v")?,
        f64s(inputs, "cost")?,
        f64s(inputs, "spend")?,
    );
    let (ro_slot, ro_cell) = (usizes(routes, "slot")?, usizes(routes, "cell")?);
    let (ro_a, ro_u, ro_lead) = (
        f64s(routes, "a")?,
        f64s(routes, "u")?,
        f64s(routes, "lead")?,
    );
    let (employed, bill) = (f64s(provinces, "employed")?, f64s(provinces, "bill")?);
    let (hh_province, hh_place) = (
        usizes(households, "province")?,
        usizes(households, "place")?,
    );
    let (hh_wage, hh_pool, hh_spend) = (
        f64s(households, "wage")?,
        f64s(households, "pool")?,
        f64s(households, "spend")?,
    );
    let (pr_hh, pr_place, pr_change) = (
        usizes(prices, "household")?,
        usizes(prices, "place")?,
        f64s(prices, "change")?,
    );
    let st_cell = usizes(stored, "cell")?;
    let st: Vec<Vec<f64>> = ["rho", "delta", "cover", "pull", "psi", "gain"]
        .iter()
        .map(|c| f64s(stored, c))
        .collect::<Result<_, _>>()?;
    let st_re = bools(stored, "re")?;
    let re: Vec<Vec<f64>> = ["re_demand", "re_supply", "re_stock", "re_normal", "re_gain"]
        .iter()
        .map(|c| f64s(stored, c))
        .collect::<Result<_, _>>()?;
    let (ix_place, ix_share) = (usizes(index, "place")?, f64s(index, "share")?);

    let mut maps = Vec::with_capacity(n);
    for b in 0..n {
        let rc = r_cells[b].clone();
        let n_cells = rc.len();
        let n_slots = r_slots[b].len();
        let n_ent = r_ent[b].len();
        let n_prov = r_provinces[b].len();
        let n_places = n_cells + n_slots;
        let bad = |what: &str| err(format!("block {b}: {what} out of its block"));
        let check = |ok: bool, what: &str| if ok { Ok(()) } else { Err(bad(what)) };
        let mut households_b: Vec<Household> = r_hh[b]
            .clone()
            .map(|r| Household {
                province: hh_province[r],
                place: hh_place[r],
                wage: hh_wage[r],
                pool: hh_pool[r],
                spend: hh_spend[r],
                prices: Vec::new(),
            })
            .collect();
        for r in r_prices[b].clone() {
            check(pr_hh[r] < households_b.len(), "a household's price")?;
            check(pr_place[r] < n_places, "a household's price place")?;
            households_b[pr_hh[r]]
                .prices
                .push((pr_place[r], pr_change[r]));
        }
        for h in &households_b {
            check(h.province < n_prov && h.place < n_places, "a household")?;
        }
        let enterprises_b: Vec<Enterprise> = r_ent[b]
            .clone()
            .map(|r| Enterprise {
                own: owns[r].then_some((own[r], own_share[r])),
                eps: eps[r],
                province: ent_province[r],
                wage: ent_wage[r],
                labour: labour[r],
            })
            .collect();
        for e in &enterprises_b {
            check(e.province < n_prov, "an enterprise's province")?;
            check(
                e.own.is_none_or(|(c, _)| c < n_cells),
                "an enterprise's cell",
            )?;
        }
        let inputs_b: Vec<Input> = r_inputs[b]
            .clone()
            .map(|r| Input {
                enterprise: in_ent[r],
                place: in_place[r],
                v: in_v[r],
                cost: in_cost[r],
                spend: in_spend[r],
            })
            .collect();
        for i in &inputs_b {
            check(i.enterprise < n_ent && i.place < n_places, "an input")?;
        }
        let routes_b: Vec<Route> = r_routes[b]
            .clone()
            .map(|r| Route {
                slot: ro_slot[r],
                cell: ro_cell[r],
                a: ro_a[r],
                u: ro_u[r],
                lead: ro_lead[r],
            })
            .collect();
        for r in &routes_b {
            check(r.slot < n_slots && r.cell < n_cells, "a route")?;
        }
        let demand_b: Vec<(usize, usize, f64)> = r_demand[b]
            .clone()
            .map(|r| (dem_i[r], dem_j[r], dem_e[r]))
            .collect();
        for &(i, j, _) in &demand_b {
            check(i < n_cells && j < n_cells, "a demand elasticity")?;
        }
        let consumer_b: Vec<(usize, usize)> = r_consumer[b]
            .clone()
            .map(|r| (con_cell[r], con_place[r]))
            .collect();
        for &(_, place) in &consumer_b {
            check(place < n_places, "a consumer price's place")?;
        }
        let stored_b: Vec<Stored> = r_stored[b]
            .clone()
            .map(|r| Stored {
                cell: st_cell[r],
                rho: st[0][r],
                delta: st[1][r],
                cover: st[2][r],
                pull: st[3][r],
                psi: st[4][r],
                gain: st[5][r],
                re: st_re[r].then_some(ReLoop {
                    demand: re[0][r],
                    supply: re[1][r],
                    stock: re[2][r],
                    normal: re[3][r],
                    gain: re[4][r],
                }),
            })
            .collect();
        for s in &stored_b {
            check(s.cell < n_cells, "a stored cell")?;
        }
        let index_b: Vec<(usize, f64)> = r_index[b]
            .clone()
            .map(|r| (ix_place[r], ix_share[r]))
            .collect();
        for &(place, _) in &index_b {
            check(place < n_places, "an index place")?;
        }
        maps.push(Map {
            cells: cell[rc.clone()].to_vec(),
            block: Block {
                gain: Vec::new(),
                j: Vec::new(),
                consumer: consumer_b,
                demand: demand_b,
                enterprises: enterprises_b,
                hold: hold[r_slots[b].clone()].to_vec(),
                inputs: inputs_b,
                routes: routes_b,
                provinces: r_provinces[b]
                    .clone()
                    .map(|r| Province {
                        employed: employed[r],
                        bill: bill[r],
                    })
                    .collect(),
                households: households_b,
                revenue: revenue[rc.clone()].to_vec(),
                response: response[rc.clone()].to_vec(),
                stored: stored_b,
                stocked: Vec::new(),
                stock: 0.0,
                anchored: None,
                wage: Wage::Given,
            },
            within: within[rc.clone()].to_vec(),
            across: across[rc].to_vec(),
            index: index_b,
        });
    }
    Ok(maps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_cell_block_groups_are_rejected_before_decoding_terms() {
        for (blocks, expected, found) in [
            (vec![2], 0, 2),
            (vec![0, 0, 2], 1, 2),
            (vec![0, 1, 0], 2, 0),
        ] {
            let cells =
                RecordBatch::try_from_iter([("block", Arc::new(UInt32Array::from(blocks)) as _)])
                    .unwrap();
            let err = decode(|_| Ok(cells.clone())).unwrap_err();
            assert_eq!(
                err.0,
                format!(
                    "econ_calib_block_cells.arrow: expected cell rows for block {expected}, found block {found}"
                )
            );
        }
    }
}
