//! The calibration tables (`specs/econ/SPEC.md`, Calibration table), keyed by pack province, as
//! `ceteris_econ::calibration` reads them; the reference inputs read back from them; the
//! summary as JSON.
//!
//! | file | columns |
//! |---|---|
//! | `econ_calib` | province u32, good u8, a, va0, l0, a_va, price, output, sales, profit, coef_0 to coef_9, stock_0 to stock_9 f64; schema metadata `calibration` (JSON: format, r, border_nu (P05 per good, ADRs 0092, 0276), passes, sinkhorn_residual, static_digest) |
//! | `econ_calib_cells` | province u32, good u8, active bool, price, consumer_price, gamma, lead, demand_elasticity, supply_elasticity, block_limit_default, block_limit_frictionless, anchored_block_limit_default, anchored_block_limit_frictionless, stock_limit_default, stock_limit_frictionless, anchored_stock_limit_default, anchored_stock_limit_frictionless, supply, demand, demand_int, demand_hh, sales, inventory f64 |
//! | `econ_calib_provinces` | province u32, w0, employment, income f64 |
//! | `econ_calib_pops` | province u32, edu u8, money, income, wage f64 |
//! | `econ_calib_pipeline` | buyer u8 (0 pops, 1 enterprises), province u32, key u8 (edu or good), good u8, ahead u8, units f64 |
//! | `econ_calib_countries` | country u32, u_star, rebate, pigl_scale, pigl_sigma (the within-pop dispersion, ADR 0094), pigl_omega_0 to pigl_omega_2, pigl_within_0 to pigl_within_9, and where demand is split (ADR 0099) gov_0 to gov_9, inv_0 to inv_9 f64 |
//! | `econ_calib_block_*` | the block map (ADR 0597), [`ceteris_econ::block_tables`] |
//!
//! Every table carries `calibration_format` [`FORMAT`] in its schema metadata.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, UInt64Type};
use arrow_array::{
    Array, ArrayRef, BooleanArray, Float64Array, RecordBatch, UInt8Array, UInt32Array,
};
use arrow_buffer::Buffer;
use arrow_cast::cast;
use arrow_ipc::reader::{FileDecoder, read_footer_length};
use arrow_ipc::writer::FileWriter;
use arrow_ipc::{CompressionType, RecordBatch as IpcBatch, root_as_footer, root_as_message};
use arrow_schema::{DataType, Field, Schema};
use ceteris_econ::block_tables;
use ceteris_reference::demand::{N_CATEGORIES, Weights};
use ceteris_reference::io::{Inputs, Mat};

use crate::border::at_border_nu;
use crate::json::Json;
use crate::steady::{FORMAT, SLOTS, Steady};

fn u32s(v: impl IntoIterator<Item = usize>) -> ArrayRef {
    Arc::new(UInt32Array::from_iter_values(
        v.into_iter()
            .map(|i| u32::try_from(i).expect("index fits u32")),
    ))
}

fn u8s(v: impl IntoIterator<Item = usize>) -> ArrayRef {
    Arc::new(UInt8Array::from_iter_values(
        v.into_iter().map(|i| u8::try_from(i).expect("key fits u8")),
    ))
}

fn f64s(v: impl IntoIterator<Item = f64>) -> ArrayRef {
    Arc::new(Float64Array::from_iter_values(v))
}

/// One table, every field nullable as pyarrow writes them, `calibration_format` and `extra` in
/// the schema metadata.
fn write_table(
    path: &Path,
    columns: Vec<(String, ArrayRef)>,
    extra: Option<(&str, String)>,
) -> Result<(), String> {
    let fields: Vec<Field> = columns
        .iter()
        .map(|(name, a)| Field::new(name, a.data_type().clone(), true))
        .collect();
    let mut metadata = BTreeMap::from([("calibration_format".to_owned(), FORMAT.to_owned())]);
    if let Some((k, v)) = extra {
        metadata.insert(k.to_owned(), v);
    }
    // arrow-rs writes schema metadata in sorted key order, so the bytes are deterministic.
    let schema = Arc::new(Schema::new_with_metadata(fields, metadata));
    let batch = RecordBatch::try_new(
        Arc::clone(&schema),
        columns.into_iter().map(|(_, a)| a).collect(),
    )
    .map_err(|e| e.to_string())?;
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::create(path).map_err(|e| err(&e))?;
    let mut w = FileWriter::try_new(BufWriter::new(file), &schema).map_err(|e| err(&e))?;
    w.write(&batch).map_err(|e| err(&e))?;
    w.finish().map_err(|e| err(&e))?;
    w.into_inner()
        .map_err(|e| err(&e))?
        .flush()
        .map_err(|e| err(&e))
}

/// A pipeline's rows (buyer x good) and each buyer's province and key.
type Buyers<'a> = (&'a [[f64; SLOTS]], &'a [usize], &'a [usize]);

fn named(name: &str, a: ArrayRef) -> (String, ArrayRef) {
    (name.to_owned(), a)
}

/// Writes the six calibration tables of `s` and its block map into `out`, created if needed, keyed by
/// `pack_province` (P,).
pub fn write(out: &Path, inp: &Inputs, s: &Steady, pack_province: &[usize]) -> Result<(), String> {
    let (n_p, n_g, n_c) = (inp.n_provinces(), inp.n_goods(), inp.n_countries());
    let edu = inp
        .pop_edu
        .as_ref()
        .ok_or("the inputs carry no pop education")?;
    if pack_province.len() != n_p {
        return Err(format!(
            "{} pack provinces for {n_p} provinces",
            pack_province.len()
        ));
    }
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let (ep, eg) = (&inp.ent_province, &inp.ent_good);
    let n_e = eg.len();
    let pack = |p: &[usize]| u32s(p.iter().map(|&p| pack_province[p]));
    let s_l = inp.ent_s_l();
    let stock = s.stock();
    let column = |m: &Mat, k: usize| f64s((0..m.rows).map(|r| m[(r, k)]));

    let meta = Json::object([
        ("format", Json::Str(FORMAT.into())),
        (
            "column_factor",
            Json::List(s.column_factor.iter().map(|&x| Json::Float(x)).collect()),
        ),
        (
            "border_nu",
            Json::List(inp.border_nu.iter().map(|&x| Json::Float(x)).collect()),
        ),
        ("passes", Json::Int(s.info.passes as i64)),
        ("sinkhorn_residual", Json::Float(s.info.sinkhorn_residual())),
        ("static_digest", Json::Str(inp.static_digest.clone())),
    ]);
    let mut ent = vec![
        named("province", pack(ep)),
        named("good", u8s(eg.iter().copied())),
        named("a", f64s(s.a.iter().copied())),
        named("va0", f64s(s.va0.iter().copied())),
        named("l0", f64s(s.l0.iter().copied())),
        named("a_va", f64s(s.a_va.iter().copied())),
        named("price", f64s((0..n_e).map(|e| s.price[(ep[e], eg[e])]))),
        named("output", f64s(s.output.iter().copied())),
        named("sales", f64s(s.value.iter().copied())),
        named("profit", f64s((0..n_e).map(|e| (1.0 - s_l[e]) * s.va0[e]))),
    ];
    ent.extend((0..n_g).map(|k| (format!("coef_{k}"), column(&s.coef, k))));
    ent.extend((0..n_g).map(|k| (format!("stock_{k}"), column(&stock, k))));
    write_table(
        &out.join("econ_calib.arrow"),
        ent,
        Some(("calibration", meta.compact())),
    )?;

    let cell_p: Vec<usize> = (0..n_p * n_g).map(|i| i / n_g).collect();
    let flat = |m: &Mat| f64s(m.data.iter().copied());
    let inventory = s.inventory();
    let sales = s.sales();
    write_table(
        &out.join("econ_calib_cells.arrow"),
        vec![
            named("province", pack(&cell_p)),
            named("good", u8s((0..n_p * n_g).map(|i| i % n_g))),
            named(
                "active",
                Arc::new(BooleanArray::from_iter(
                    inp.active.iter().flatten().map(|&a| Some(a)),
                )),
            ),
            named("price", flat(&s.price)),
            named("consumer_price", flat(&s.consumer)),
            named("gamma", flat(&s.gamma)),
            named("lead", flat(&s.lead)),
            named("demand_elasticity", flat(&s.demand_elasticity)),
            named("supply_elasticity", flat(&s.supply_elasticity)),
            named("block_limit_default", flat(&s.block_limit[0])),
            named("block_limit_frictionless", flat(&s.block_limit[1])),
            named(
                "anchored_block_limit_default",
                flat(&s.anchored_block_limit[0]),
            ),
            named(
                "anchored_block_limit_frictionless",
                flat(&s.anchored_block_limit[1]),
            ),
            named("stock_limit_default", flat(&s.stock_limit[0][0])),
            named("stock_limit_frictionless", flat(&s.stock_limit[0][1])),
            named("anchored_stock_limit_default", flat(&s.stock_limit[1][0])),
            named(
                "anchored_stock_limit_frictionless",
                flat(&s.stock_limit[1][1]),
            ),
            named("supply", flat(&s.supply)),
            named("demand", flat(&sales)),
            named("demand_int", flat(&s.orders[0])),
            named("demand_hh", flat(&s.orders[1])),
            named("sales", flat(&sales)),
            named("inventory", flat(&inventory)),
        ],
        None,
    )?;

    let bincount = |index: &[usize], w: &[f64]| {
        let mut out = vec![0.0; n_p];
        for (&i, &w) in index.iter().zip(w) {
            out[i] += w;
        }
        out
    };
    let provinces: Vec<usize> = (0..n_p).collect();
    write_table(
        &out.join("econ_calib_provinces.arrow"),
        vec![
            named("province", pack(&provinces)),
            named("w0", f64s(s.w0.iter().copied())),
            named("employment", f64s(bincount(ep, &s.l0))),
            named("income", f64s(bincount(&inp.pop_province, &s.pop_income))),
        ],
        None,
    )?;

    write_table(
        &out.join("econ_calib_pops.arrow"),
        vec![
            named("province", pack(&inp.pop_province)),
            named("edu", u8s(edu.iter().copied())),
            named("money", f64s(s.pop_money())),
            named("income", f64s(s.pop_income.iter().copied())),
            named("wage", f64s(s.pop_wage.iter().copied())),
        ],
        None,
    )?;

    let (mut buyer, mut province, mut key, mut good, mut ahead, mut units) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    let buyers: [Buyers; 2] = [
        (&s.pop_pipeline, &inp.pop_province, edu),
        (&s.ent_pipeline, ep, eg),
    ];
    for (kind, (pipeline, at, keys)) in buyers.into_iter().enumerate() {
        for (row, slots) in pipeline.iter().enumerate() {
            let (b, g) = (row / n_g, row % n_g);
            for (j, &u) in slots.iter().enumerate().filter(|&(_, &u)| u > 0.0) {
                buyer.push(kind);
                province.push(at[b]);
                key.push(keys[b]);
                good.push(g);
                ahead.push(j + 1);
                units.push(u);
            }
        }
    }
    write_table(
        &out.join("econ_calib_pipeline.arrow"),
        vec![
            named("buyer", u8s(buyer)),
            named("province", pack(&province)),
            named("key", u8s(key)),
            named("good", u8s(good)),
            named("ahead", u8s(ahead)),
            named("units", f64s(units)),
        ],
        None,
    )?;

    let w = &s.weights;
    let mut countries = vec![
        named("country", u32s(0..n_c)),
        named("u_star", f64s(s.u_star.iter().copied())),
        named("rebate", f64s(s.rebate.iter().copied())),
        named("pigl_scale", f64s(w.scale.iter().copied())),
        named("pigl_sigma", f64s(w.sigma.iter().copied())),
    ];
    countries.extend((0..N_CATEGORIES).map(|c| (format!("pigl_omega_{c}"), column(&w.omega, c))));
    countries.extend((0..n_g).map(|g| (format!("pigl_within_{g}"), column(&w.within, g))));
    // government's and investment's spending shares (ADR 0099), where the inputs split demand
    if w.gov.rows > 0 {
        countries.extend((0..n_g).map(|g| (format!("gov_{g}"), column(&w.gov, g))));
        countries.extend((0..n_g).map(|g| (format!("inv_{g}"), column(&w.inv, g))));
    }
    write_table(&out.join("econ_calib_countries.arrow"), countries, None)?;

    // the block map a run measures its own limits from (ADR 0597)
    for (name, columns) in block_tables::TABLES
        .iter()
        .zip(block_tables::encode(&s.blocks))
    {
        write_table(&out.join(format!("{name}.arrow")), columns, None)?;
    }
    Ok(())
}

// Compressed tables are held in memory. These limits leave room for the world pack:
// even a dense four-slot pipeline for 4,594 provinces and 10 goods is about 29 MiB.
const MAX_DECODED_BUFFER: usize = 64 << 20;
const MAX_DECODED_TABLE: usize = 256 << 20;

fn read_region(file: &mut File, offset: u64, len: usize, end: u64) -> Result<Vec<u8>, String> {
    if offset > end || len as u64 > end - offset {
        return Err("IPC region extends past the end of its section".into());
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(len).map_err(|e| e.to_string())?;
    bytes.resize(len, 0);
    file.seek(SeekFrom::Start(offset))
        .map_err(|e| e.to_string())?;
    file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn check_buffers(
    batch: IpcBatch<'_>,
    body: &[u8],
    buffer_limit: usize,
    remaining: &mut usize,
) -> Result<(), String> {
    let compressed = if let Some(compression) = batch.compression() {
        // Zstandard's bulk decoder cannot write beyond the advertised length. Other codecs
        // (such as Arrow's LZ4 stream decoder) need their own output bound.
        if compression.codec() != CompressionType::ZSTD {
            return Err("unsupported IPC compression codec".into());
        }
        true
    } else {
        false
    };
    for buffer in batch.buffers().ok_or("IPC batch has no buffer list")? {
        let offset = usize::try_from(buffer.offset()).map_err(|_| "invalid IPC buffer offset")?;
        let length = usize::try_from(buffer.length()).map_err(|_| "invalid IPC buffer length")?;
        let bytes = body
            .get(offset..)
            .and_then(|tail| tail.get(..length))
            .ok_or("IPC buffer extends past its batch body")?;
        if compressed && !bytes.is_empty() {
            let prefix = bytes
                .first_chunk::<8>()
                .ok_or("short IPC compression prefix")?;
            let decoded = match i64::from_le_bytes(*prefix) {
                -1 => bytes.len() - prefix.len(),
                n => usize::try_from(n).map_err(|_| "invalid IPC decoded buffer length")?,
            };
            if decoded > buffer_limit {
                return Err(format!(
                    "IPC decoded buffer exceeds the {buffer_limit} byte limit"
                ));
            }
            *remaining = remaining
                .checked_sub(decoded)
                .ok_or("IPC decoded table exceeds its byte budget")?;
        }
    }
    Ok(())
}

fn read_table(
    file: &mut File,
    name: String,
    buffer_limit: usize,
    mut remaining: usize,
) -> Result<Table, String> {
    let trailer_offset = file.seek(SeekFrom::End(-10)).map_err(|e| e.to_string())?;
    let mut trailer = [0; 10];
    file.read_exact(&mut trailer).map_err(|e| e.to_string())?;
    let footer_len = read_footer_length(trailer).map_err(|e| e.to_string())?;
    let footer_offset = trailer_offset
        .checked_sub(footer_len as u64)
        .ok_or("IPC footer extends past the start of the file")?;
    let footer_bytes = read_region(file, footer_offset, footer_len, trailer_offset)?;
    let footer = root_as_footer(&footer_bytes).map_err(|e| e.to_string())?;
    let ipc_schema = footer.schema().ok_or("IPC footer has no schema")?;
    if !ipc_schema.endianness().equals_to_target_endianness() {
        return Err("IPC schema endianness does not match the target".into());
    }
    let schema = arrow_ipc::convert::try_fb_to_schema(ipc_schema).map_err(|e| e.to_string())?;
    let metadata = schema
        .metadata()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut decoder = FileDecoder::new(Arc::new(schema), footer.version());
    let mut batches = Vec::new();

    let records = footer
        .recordBatches()
        .ok_or("IPC footer has no record batches")?;
    for (blocks, dictionary) in [(footer.dictionaries(), true), (Some(records), false)] {
        for block in blocks.into_iter().flatten() {
            let offset = u64::try_from(block.offset()).map_err(|_| "invalid IPC block offset")?;
            let meta_len = usize::try_from(block.metaDataLength())
                .map_err(|_| "invalid IPC block metadata length")?;
            let body_len =
                usize::try_from(block.bodyLength()).map_err(|_| "invalid IPC block body length")?;
            let len = meta_len
                .checked_add(body_len)
                .ok_or("invalid IPC block length")?;
            let bytes = read_region(file, offset, len, footer_offset)?;
            let (message, body) = bytes.split_at(meta_len);
            // Match FileDecoder's legacy and continuation-marker framing. Check the same
            // bytes that it will decode, including dictionaries loaded before record batches.
            let marker = message.first_chunk::<4>().ok_or("short IPC message")?;
            let header_at = if *marker == [0xff; 4] { 8 } else { 4 };
            let header = message.get(header_at..).ok_or("short IPC message")?;
            let message = root_as_message(header).map_err(|e| e.to_string())?;
            let batch = if dictionary {
                Some(
                    message
                        .header_as_dictionary_batch()
                        .and_then(|d| d.data())
                        .ok_or("IPC dictionary has no batch")?,
                )
            } else {
                message.header_as_record_batch()
            };
            if let Some(batch) = batch {
                check_buffers(batch, body, buffer_limit, &mut remaining)?;
            }
            let buffer = Buffer::from_vec(bytes);
            if dictionary {
                decoder
                    .read_dictionary(block, &buffer)
                    .map_err(|e| e.to_string())?;
            } else {
                let Some(batch) = decoder
                    .read_record_batch(block, &buffer)
                    .map_err(|e| e.to_string())?
                else {
                    break;
                };
                batches.push(batch);
            }
        }
    }
    Ok(Table {
        name,
        batches,
        metadata,
    })
}

/// One Arrow table, its batches concatenated column by column on read.
pub(crate) struct Table {
    name: String,
    batches: Vec<RecordBatch>,
    metadata: BTreeMap<String, String>,
}

impl Table {
    pub(crate) fn open(path: &Path) -> Result<Table, String> {
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        read_table(
            &mut file,
            name.clone(),
            MAX_DECODED_BUFFER,
            MAX_DECODED_TABLE,
        )
        .map_err(|e| format!("{name}: {e}"))
    }

    pub(crate) fn has(&self, col: &str) -> bool {
        self.batches
            .first()
            .is_some_and(|b| b.column_by_name(col).is_some())
    }

    fn column(&self, col: &str, to: &DataType) -> Result<Vec<ArrayRef>, String> {
        self.batches
            .iter()
            .map(|b| {
                let a = b
                    .column_by_name(col)
                    .ok_or_else(|| format!("{}: no column {col}", self.name))?;
                if a.null_count() > 0 {
                    return Err(format!("{}.{col}: nulls", self.name));
                }
                cast(a, to).map_err(|e| format!("{}.{col}: {e}", self.name))
            })
            .collect()
    }

    pub(crate) fn f64(&self, col: &str) -> Result<Vec<f64>, String> {
        Ok(self
            .column(col, &DataType::Float64)?
            .iter()
            .flat_map(|a| a.as_primitive::<Float64Type>().values().to_vec())
            .collect())
    }

    pub(crate) fn strings(&self, col: &str) -> Result<Vec<String>, String> {
        Ok(self
            .column(col, &DataType::Utf8)?
            .iter()
            .flat_map(|a| {
                a.as_string::<i32>()
                    .iter()
                    .map(|s| s.unwrap_or_default().to_owned())
                    .collect::<Vec<_>>()
            })
            .collect())
    }

    pub(crate) fn bool(&self, col: &str) -> Result<Vec<bool>, String> {
        Ok(self
            .column(col, &DataType::Boolean)?
            .iter()
            .flat_map(|a| a.as_boolean().values().iter().collect::<Vec<_>>())
            .collect())
    }

    pub(crate) fn rows(&self) -> usize {
        self.batches.iter().map(RecordBatch::num_rows).sum()
    }

    pub(crate) fn usize(&self, col: &str) -> Result<Vec<usize>, String> {
        Ok(self
            .column(col, &DataType::UInt64)?
            .iter()
            .flat_map(|a| a.as_primitive::<UInt64Type>().values().to_vec())
            .map(|v| v as usize)
            .collect())
    }
}

/// (C,) u* of the pack's `econ_countries.arrow`, in its row order (the export's country order).
pub fn read_u_star(pack: &Path) -> Result<Vec<f64>, String> {
    Table::open(&pack.join("econ_countries.arrow"))?.f64("u_star")
}

/// (P,) the pack province of each province of an export from a pack (`pack_provinces.arrow`).
pub fn read_pack_provinces(export: &Path) -> Result<Vec<usize>, String> {
    Table::open(&export.join("pack_provinces.arrow"))?.usize("pack")
}

/// The dark distance cost a calibration was solved at (ADR 0272): `epsilon`, `ln d_0` per theta
/// class, the epsilon scale s_c per class (ADR 0375) and the country-pair `ln d` row-major, NaN
/// where a pair has no distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Distance {
    pub epsilon: f64,
    pub ln_d0: Vec<f64>,
    pub scale: Vec<f64>,
    pub ln_d: Vec<f64>,
}

const DISTANCE_CLASS: &str = "econ_calib_distance_class.arrow";
const DISTANCE_PAIRS: &str = "econ_calib_distance.arrow";

/// Writes `econ_calib_distance_class` (class u8, ln_d0 f64, epsilon f64, scale f64) and
/// `econ_calib_distance` (a u32, b u32, ln_d f64, pairs with a distance) into `out`. A class
/// without a linked pair has no `ln d_0` and is written as 0.
pub fn write_distance(out: &Path, d: &Distance) -> Result<(), String> {
    fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let n = d.ln_d.len().isqrt();
    write_table(
        &out.join(DISTANCE_CLASS),
        vec![
            named("class", u8s(0..d.ln_d0.len())),
            named(
                "ln_d0",
                f64s(d.ln_d0.iter().map(|&v| if v.is_finite() { v } else { 0.0 })),
            ),
            named("epsilon", f64s(d.ln_d0.iter().map(|_| d.epsilon))),
            named("scale", f64s(d.scale.iter().copied())),
        ],
        None,
    )?;
    let pairs: Vec<usize> = (0..n * n).filter(|&k| d.ln_d[k].is_finite()).collect();
    write_table(
        &out.join(DISTANCE_PAIRS),
        vec![
            named("a", u32s(pairs.iter().map(|k| k / n))),
            named("b", u32s(pairs.iter().map(|k| k % n))),
            named("ln_d", f64s(pairs.iter().map(|&k| d.ln_d[k]))),
        ],
        None,
    )
}

/// Removes the dark distance tables of an earlier calibration from `out`.
pub fn clear_distance(out: &Path) -> Result<(), String> {
    for name in [DISTANCE_CLASS, DISTANCE_PAIRS] {
        match fs::remove_file(out.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {e}", out.join(name).display()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The dark distance cost of the calibration tables in `pack` for `n_countries` countries, or
/// `None` where they have none (epsilon 0).
pub fn read_distance(pack: &Path, n_countries: usize) -> Result<Option<Distance>, String> {
    if !pack.join(DISTANCE_CLASS).exists() {
        return Ok(None);
    }
    let classes = Table::open(&pack.join(DISTANCE_CLASS))?;
    let epsilon = *classes
        .f64("epsilon")?
        .first()
        .ok_or("econ_calib_distance_class.arrow is empty")?;
    let ln_d0 = classes.f64("ln_d0")?;
    let scale = classes.f64("scale")?;
    let pairs = Table::open(&pack.join(DISTANCE_PAIRS))?;
    let mut ln_d = vec![f64::NAN; n_countries * n_countries];
    for ((a, b), l) in pairs
        .usize("a")?
        .into_iter()
        .zip(pairs.usize("b")?)
        .zip(pairs.f64("ln_d")?)
    {
        if a >= n_countries || b >= n_countries {
            return Err(format!(
                "econ_calib_distance.arrow: pair ({a}, {b}) of {n_countries} countries"
            ));
        }
        ln_d[a * n_countries + b] = l;
    }
    Ok(Some(Distance {
        epsilon,
        ln_d0,
        scale,
        ln_d,
    }))
}

/// P05 of each of `n_goods` goods in the calibration tables installed in `pack` (ADRs 0092,
/// 0276): the border friction their steady state was solved at.
pub fn read_border_nu(pack: &Path, n_goods: usize) -> Result<Vec<f64>, String> {
    let ent = Table::open(&pack.join("econ_calib.arrow"))?;
    if ent.metadata.get("calibration_format").map(String::as_str) != Some(FORMAT) {
        return Err(format!(
            "econ_calib.arrow: calibration format is not {FORMAT}"
        ));
    }
    let meta: serde_json::Value = serde_json::from_str(
        ent.metadata
            .get("calibration")
            .ok_or("econ_calib.arrow has no calibration metadata")?,
    )
    .map_err(|e| format!("econ_calib.arrow: {e}"))?;
    border_nu_of(&meta, n_goods)
}

fn border_nu_of(meta: &serde_json::Value, n_goods: usize) -> Result<Vec<f64>, String> {
    meta["border_nu"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .map(serde_json::Value::as_f64)
                .collect::<Option<Vec<_>>>()
        })
        .filter(|v| v.len() == n_goods)
        .ok_or_else(|| "econ_calib.arrow: border_nu is not one number per good".to_owned())
}

/// [`crate::steady::reference_inputs`] and [`crate::steady::reference_point`] from the
/// calibration tables installed in `pack`, for the export `inp` of that pack's data state
/// (`pack_province` its `pack_provinces` column), without calibrating again; errs for tables of
/// other inputs.
pub fn read_reference(
    pack: &Path,
    inp: &Inputs,
    pack_province: &[usize],
) -> Result<(Inputs, Vec<f64>), String> {
    let read = |name: &str| -> Result<Table, String> {
        let t = Table::open(&pack.join(name))?;
        if t.metadata.get("calibration_format").map(String::as_str) != Some(FORMAT) {
            return Err(format!("{name}: calibration format is not {FORMAT}"));
        }
        Ok(t)
    };
    let ent = read("econ_calib.arrow")?;
    let meta: serde_json::Value = serde_json::from_str(
        ent.metadata
            .get("calibration")
            .ok_or("econ_calib.arrow has no calibration metadata")?,
    )
    .map_err(|e| format!("econ_calib.arrow: {e}"))?;
    if meta["static_digest"].as_str() != Some(inp.static_digest.as_str()) {
        return Err("the calibration tables belong to other inputs".into());
    }
    let border_nu = border_nu_of(&meta, inp.n_goods())?;
    // the export holds the data state's: the calibration was solved with its dark distance cost
    // (ADR 0272) and at its own border friction, in that order
    let with_distance = match read_distance(pack, inp.n_countries())? {
        Some(d) => crate::epsilon::at_distance(inp, &d)?,
        None => inp.clone(),
    };
    let calibrated = at_border_nu(&with_distance, &border_nu)?;
    let inp = &calibrated;
    let n_g = inp.n_goods();
    let rows = |t: &Table, key: &str| -> Result<BTreeMap<(usize, usize), usize>, String> {
        let (p, k) = (t.usize("province")?, t.usize(key)?);
        Ok(p.into_iter()
            .zip(k)
            .enumerate()
            .map(|(r, pk)| (pk, r))
            .collect())
    };
    let missing = |what: &str| format!("the calibration tables have no row for {what}");
    let row = rows(&ent, "good")?;
    let e: Vec<usize> = inp
        .ent_province
        .iter()
        .zip(&inp.ent_good)
        .map(|(&p, &g)| {
            row.get(&(pack_province[p], g))
                .copied()
                .ok_or_else(|| missing("an enterprise"))
        })
        .collect::<Result<_, _>>()?;
    let col = |name: &str| -> Result<Vec<f64>, String> {
        let v = ent.f64(name)?;
        Ok(e.iter().map(|&r| v[r]).collect())
    };
    let coef_cols = (0..n_g)
        .map(|k| col(&format!("coef_{k}")))
        .collect::<Result<Vec<_>, _>>()?;
    let coef = Mat::from_fn(e.len(), n_g, |r, k| coef_cols[k][r]);

    let provinces = read("econ_calib_provinces.arrow")?;
    let at: BTreeMap<usize, usize> = provinces
        .usize("province")?
        .into_iter()
        .enumerate()
        .map(|(r, p)| (p, r))
        .collect();
    let w0_rows = provinces.f64("w0")?;
    let w0: Vec<f64> = pack_province
        .iter()
        .map(|p| {
            at.get(p)
                .map(|&r| w0_rows[r])
                .ok_or_else(|| missing("a province"))
        })
        .collect::<Result<_, _>>()?;

    let countries = read("econ_calib_countries.arrow")?;
    let n_c = countries.f64("pigl_scale")?.len();
    let by_column = |prefix: &str, n: usize| -> Result<Mat, String> {
        let cols = (0..n)
            .map(|j| countries.f64(&format!("{prefix}{j}")))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Mat::from_fn(n_c, n, |c, j| cols[j][c]))
    };
    let weights = Weights {
        scale: countries.f64("pigl_scale")?,
        omega: by_column("pigl_omega_", N_CATEGORIES)?,
        within: by_column("pigl_within_", n_g)?,
        sigma: countries.f64("pigl_sigma")?,
        gov: if countries.has("gov_0") {
            by_column("gov_", n_g)?
        } else {
            Mat::zeros(0, n_g)
        },
        inv: if countries.has("inv_0") {
            by_column("inv_", n_g)?
        } else {
            Mat::zeros(0, n_g)
        },
    };

    let cells = read("econ_calib_cells.arrow")?;
    let at = rows(&cells, "good")?;
    let n_p = inp.n_provinces();
    let cell = |name: &str| -> Result<Vec<f64>, String> {
        let v = cells.f64(name)?;
        (0..n_p * n_g)
            .map(|i| {
                at.get(&(pack_province[i / n_g], i % n_g))
                    .map(|&r| v[r])
                    .ok_or_else(|| missing("a cell"))
            })
            .collect()
    };
    let price = cell("price")?;
    let gamma = cell("gamma")?;

    let mut reference = inp.clone();
    reference.ent_a = col("a")?;
    reference.ent_va0 = col("va0")?;
    reference.ent_l0 = col("l0")?;
    reference.w0.clone_from(&w0);
    reference.u_star = countries.f64("u_star")?;
    reference.calibrated_coef = Some(coef);
    reference.calibrated_a_va = Some(col("a_va")?);
    reference.calibrated_weights = Some(weights);
    reference.gamma = Some(Mat {
        rows: n_p,
        cols: n_g,
        data: gamma,
    });
    let mut x: Vec<f64> = inp.active_cells().iter().map(|&i| price[i].ln()).collect();
    x.extend(w0.iter().map(|w| w.ln()));
    Ok((reference, x))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow_array::builder::StringDictionaryBuilder;
    use arrow_array::types::Int32Type;
    use arrow_ipc::writer::IpcWriteOptions;

    fn ipc_file(batch: &RecordBatch, count: usize, codec: Option<CompressionType>) -> File {
        let mut file = tempfile::tempfile().unwrap();
        let options = IpcWriteOptions::default()
            .try_with_compression(codec)
            .unwrap();
        let mut writer =
            FileWriter::try_new_with_options(&mut file, &batch.schema(), options).unwrap();
        for _ in 0..count {
            writer.write(batch).unwrap();
        }
        writer.finish().unwrap();
        file
    }

    #[test]
    fn compressed_table_checks_buffer_and_cumulative_limits() {
        let batch = RecordBatch::try_from_iter([("u_star", f64s([1.0; 512]))]).unwrap();
        let mut file = ipc_file(&batch, 2, Some(CompressionType::ZSTD));
        let load = |file: &mut File, buffer, table| read_table(file, "test".into(), buffer, table);
        assert!(
            load(&mut file, 4095, 8320)
                .err()
                .unwrap()
                .contains("decoded buffer")
        );
        assert!(
            load(&mut file, 4096, 8319)
                .err()
                .unwrap()
                .contains("decoded table")
        );
        let table = load(&mut file, 4096, 8320).unwrap();
        assert_eq!(table.f64("u_star").unwrap(), vec![1.0; 1024]);

        let mut plain = ipc_file(&batch, 2, None);
        let table = load(&mut plain, 0, 0).unwrap();
        assert_eq!(table.f64("u_star").unwrap(), vec![1.0; 1024]);
    }

    #[test]
    fn compressed_dictionary_uses_the_same_budget() {
        let text = "x".repeat(4096);
        let mut builder = StringDictionaryBuilder::<Int32Type>::new();
        builder.append(&text).unwrap();
        let batch =
            RecordBatch::try_from_iter([("code", Arc::new(builder.finish()) as ArrayRef)]).unwrap();
        let mut file = ipc_file(&batch, 1, Some(CompressionType::ZSTD));

        // Dictionary offsets and values, the raw key, and both validity bytes count.
        let short = read_table(&mut file, "test".into(), 4096, 4096 + 8 + 4 + 2 - 1);
        assert!(short.err().unwrap().contains("decoded table"));
        let table = read_table(&mut file, "test".into(), 4096, 4096 + 8 + 4 + 2).unwrap();
        assert_eq!(table.strings("code").unwrap(), vec![text]);
    }
}
