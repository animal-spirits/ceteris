//! Readers of the econ sources in the fetch cache: each turns one file into typed rows, as the
//! Python readers of `packs/econ` did, value for value.

pub mod aamne;
pub mod baci;
pub mod downscale;
pub mod ds140;
pub mod dyb;
pub mod eia;
pub mod factories;
pub mod faostat;
pub mod fiscal;
pub mod fuel;
pub mod gem;
pub mod geojson;
pub mod hlw;
pub mod icio;
pub mod migrants;
pub mod natural_earth;
pub mod people;
pub mod primap;
pub mod sdmx;
pub mod sea;
pub mod tariffs;
pub mod wdi;
pub mod wid;
pub mod wpp;
pub mod wup;
pub mod xlsx;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, ErrorKind, Read};
use std::path::Path;

use csv::StringRecord;
use zip::ZipArchive;

/// A value from another year is used when it lies within this many years before the pack's
/// origin year (ADR 0812).
pub const WINDOW: i64 = 5;

/// Values by year.
pub type ByYear = BTreeMap<i64, f64>;

/// Value of the year nearest `year` within `window` years (the earlier year on a tie). For
/// validation data only: a pack input reads back from its origin (`latest_year`).
pub fn nearest_year(series: &ByYear, year: i64, window: i64) -> Option<f64> {
    series
        .iter()
        .filter(|(y, _)| (**y - year).abs() <= window)
        .min_by_key(|(y, _)| ((**y - year).abs(), **y))
        .map(|(_, v)| *v)
}

/// The latest year of `series` from `year - window` to `year`, with its value: an origin reads no
/// data dated after it (ADR 0812, ADR 0462 applied to data years).
pub fn latest_entry(series: &ByYear, year: i64, window: i64) -> Option<(i64, f64)> {
    series
        .range(year - window..=year)
        .next_back()
        .map(|(y, v)| (*y, *v))
}

/// Value of the latest year from `year - window` to `year` (`latest_entry`).
pub fn latest_year(series: &ByYear, year: i64, window: i64) -> Option<f64> {
    latest_entry(series, year, window).map(|(_, v)| v)
}

/// The value of every series that has one, of the latest year within `WINDOW` before `year`.
pub fn latest(series: &BTreeMap<String, ByYear>, year: i64) -> BTreeMap<String, f64> {
    series
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), latest_year(v, year, WINDOW)?)))
        .collect()
}

pub fn err(path: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

/// Runs `f` on the first member of the zip at `path` (in directory order) whose name `pick` accepts.
pub fn with_member<T>(
    path: &Path,
    pick: impl Fn(&str) -> bool,
    f: impl FnOnce(&mut dyn Read) -> Result<T, String>,
) -> Result<T, String> {
    with_member_size(path, pick, None, f)
}

pub(crate) fn with_member_limit<T>(
    path: &Path,
    pick: impl Fn(&str) -> bool,
    max_bytes: usize,
    f: impl FnOnce(&mut dyn Read) -> Result<T, String>,
) -> Result<T, String> {
    with_member_size(path, pick, Some(max_bytes), f)
}

fn member_limit_error(path: &Path, max_bytes: usize) -> String {
    err(
        path,
        format_args!("ZIP member exceeds {max_bytes} decompressed bytes"),
    )
}

fn with_member_size<T>(
    path: &Path,
    pick: impl Fn(&str) -> bool,
    max_bytes: Option<usize>,
    f: impl FnOnce(&mut dyn Read) -> Result<T, String>,
) -> Result<T, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| err(path, e))?;
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).map_err(|e| err(path, e))?;
        let name = member.name().map_err(|e| err(path, e))?.into_owned();
        if pick(&name) {
            if let Some(max_bytes) = max_bytes
                && member.size() > max_bytes as u64
            {
                return Err(member_limit_error(path, max_bytes));
            }
            // The default ZIP reader also checks actual output against the declared size
            // on every read, including for streaming consumers.
            return f(&mut member);
        }
    }
    Err(err(path, "no matching member"))
}

/// The bytes of the first member of the zip at `path` whose name `pick` accepts.
/// Returns an error if the member exceeds 256 MiB after decompression.
/// Use [`read_member_with_limit`] when the expected dataset has a smaller bound.
pub fn read_member(path: &Path, pick: impl Fn(&str) -> bool) -> Result<Vec<u8>, String> {
    read_member_with_limit(path, pick, 256 * 1024 * 1024)
}

/// Like [`read_member`], with a trusted limit in decompressed bytes.
pub fn read_member_with_limit(
    path: &Path,
    pick: impl Fn(&str) -> bool,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    with_member_limit(path, pick, max_bytes, |r| {
        let mut out = Vec::new();
        let mut chunk = [0; 8192];
        loop {
            let remaining = max_bytes - out.len();
            // At the limit, probe EOF without growing the vector. Reading through EOF
            // lets the ZIP reader verify the CRC even for an exact-limit member.
            let read_len = remaining.clamp(1, chunk.len());
            let n = match r.read(&mut chunk[..read_len]) {
                Ok(0) => return Ok(out),
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(err(path, e)),
            };
            if n > remaining {
                return Err(member_limit_error(path, max_bytes));
            }
            let needed = out.len() + n;
            if needed > out.capacity() {
                let capacity = needed.max(out.capacity().saturating_mul(2)).min(max_bytes);
                out.try_reserve_exact(capacity - out.len())
                    .map_err(|e| err(path, e))?;
            }
            out.extend_from_slice(&chunk[..n]);
        }
    })
}

/// A record budget with room for ICIO's roughly 4,600 columns, even at dozens of bytes per
/// column. Count raw CSV bytes, including quotes, delimiters and skipped blank lines.
const MAX_RECORD_BYTES: u64 = 256 * 1024;

struct CsvInput<R> {
    inner: R,
    limits: Option<CsvLimits>,
}

struct CsvLimits {
    bytes_read: u64,
    max_input: u64,
    max_record: u64,
    record_end: u64,
}

impl<R: Read> Read for CsvInput<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Some(limits) = &mut self.limits else {
            return self.inner.read(buf);
        };
        let end = limits.max_input.min(limits.record_end);
        let remaining = end - limits.bytes_read;
        if buf.is_empty() {
            return Ok(0);
        }
        if remaining == 0 {
            // Distinguish EOF at the boundary from an overrun. Never give the parser
            // the probe byte or make an overrun look like the end of a valid CSV.
            if self.inner.read(&mut [0])? == 0 {
                return Ok(0);
            }
            let (kind, limit) = if end == limits.max_input {
                ("expanded CSV", limits.max_input)
            } else {
                ("CSV record", limits.max_record)
            };
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{kind} exceeds {limit} bytes"),
            ));
        }
        let len = remaining.min(buf.len() as u64) as usize;
        let n = self.inner.read(&mut buf[..len])?;
        limits.bytes_read += n as u64;
        Ok(n)
    }
}

fn read_csv_record<R: Read>(
    reader: &mut csv::Reader<CsvInput<R>>,
    row: &mut StringRecord,
) -> csv::Result<bool> {
    // csv reports consumed bytes, while Read may be ahead because of buffering.
    // Base the next budget on the consumed offset so read-ahead counts towards it.
    let start = reader.position().byte();
    if let Some(limits) = &mut reader.get_mut().limits {
        limits.record_end = start.saturating_add(limits.max_record);
    }
    reader.read_record(row)
}

/// A CSV file read as Python's `csv.DictReader` reads it: a header row naming the columns (the
/// last of a repeated name wins), rows of any length, a missing cell read as empty.
pub(crate) struct Csv<R: Read> {
    reader: csv::Reader<CsvInput<R>>,
    header: Vec<String>,
    columns: BTreeMap<String, usize>,
    origin: String,
}

impl<R: Read> Csv<R> {
    pub fn new(input: R, origin: &Path) -> Result<Self, String> {
        Self::new_delimited(input, origin, b',')
    }

    pub fn new_delimited(input: R, origin: &Path, delimiter: u8) -> Result<Self, String> {
        Self::open(
            CsvInput {
                inner: input,
                limits: None,
            },
            origin,
            delimiter,
        )
    }

    pub fn new_bounded(input: R, origin: &Path, max_input: u64) -> Result<Self, String> {
        Self::with_limits(input, origin, max_input, MAX_RECORD_BYTES)
    }

    fn with_limits(
        input: R,
        origin: &Path,
        max_input: u64,
        max_record: u64,
    ) -> Result<Self, String> {
        let limits = CsvLimits {
            bytes_read: 0,
            max_input,
            max_record,
            record_end: 0,
        };
        Self::open(
            CsvInput {
                inner: input,
                limits: Some(limits),
            },
            origin,
            b',',
        )
    }

    fn open(input: CsvInput<R>, origin: &Path, delimiter: u8) -> Result<Self, String> {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .flexible(true)
            .from_reader(input);
        let mut header = StringRecord::new();
        read_csv_record(&mut reader, &mut header).map_err(|e| err(origin, e))?;
        let header: Vec<String> = header
            .iter()
            .enumerate()
            .map(|(i, name)| {
                if i == 0 {
                    name.trim_start_matches('\u{feff}')
                } else {
                    name
                }
                .to_owned()
            })
            .collect();
        let columns = header
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), i))
            .collect();
        Ok(Csv {
            reader,
            header,
            columns,
            origin: origin.display().to_string(),
        })
    }

    /// The column names, in order.
    pub fn header(&self) -> &[String] {
        &self.header
    }

    /// Index of a column; a missing column is an error, as the KeyError of the Python reader.
    pub fn col(&self, name: &str) -> Result<usize, String> {
        self.columns
            .get(name)
            .copied()
            .ok_or_else(|| format!("{}: no column {name}", self.origin))
    }

    /// Byte offset just past the row read last.
    pub fn offset(&self) -> u64 {
        self.reader.position().byte()
    }

    /// Reads the next row into `row`; false at the end.
    pub fn next(&mut self, row: &mut StringRecord) -> Result<bool, String> {
        read_csv_record(&mut self.reader, row).map_err(|e| format!("{}: {e}", self.origin))
    }
}

/// Cell `i` of a row, empty when the row is short.
pub(crate) fn cell(row: &StringRecord, i: usize) -> &str {
    row.get(i).unwrap_or("")
}

/// Python's `float(text)`, an error where it raises.
pub(crate) fn float(text: &str, origin: &str) -> Result<f64, String> {
    crate::numeric::parse_f64(text)
        .ok_or_else(|| format!("{origin}: could not convert '{text}' to float"))
}

/// Python's `int(text)` of a decimal integer.
pub(crate) fn int(text: &str, origin: &str) -> Result<i64, String> {
    let t = text.trim();
    let t = t.strip_prefix('+').unwrap_or(t);
    if t.is_empty() || t.starts_with('_') || t.ends_with('_') || t.contains("__") {
        return Err(format!("{origin}: invalid literal for int(): '{text}'"));
    }
    t.replace('_', "")
        .parse()
        .map_err(|_| format!("{origin}: invalid literal for int(): '{text}'"))
}

/// Opens a plain CSV file in the cache.
pub(crate) fn open_csv(path: &Path) -> Result<Csv<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    Csv::new(BufReader::new(file), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_member_limit_checks_the_selected_member_and_accepts_exact_size() {
        use std::io::Write;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("members.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let payload = vec![b'x'; 9000];
        for (name, bytes) in [("ignored", payload.as_slice()), ("selected", b"ok")] {
            zip.start_file(name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();

        assert_eq!(
            read_member_with_limit(&path, |n| n == "selected", 2).unwrap(),
            b"ok"
        );
        let out = read_member_with_limit(&path, |n| n == "ignored", payload.len()).unwrap();
        assert_eq!(out, payload);
        assert!(out.capacity() <= payload.len());
        let error = with_member_limit::<()>(
            &path,
            |n| n == "ignored",
            payload.len() - 1,
            |_| panic!("oversized ZIP member reached the consumer"),
        )
        .unwrap_err();
        assert!(error.contains("ZIP member exceeds 8999 decompressed bytes"));
    }

    #[test]
    fn nearest_year_prefers_the_closest_and_the_earlier_on_a_tie() {
        let s: ByYear = [(1998, 1.0), (2002, 2.0), (2010, 3.0)].into();
        assert_eq!(nearest_year(&s, 2000, 5), Some(1.0));
        let s: ByYear = [(2003, 2.0), (2010, 3.0)].into();
        assert_eq!(nearest_year(&s, 2000, 5), Some(2.0));
        let s: ByYear = [(2010, 3.0)].into();
        assert_eq!(nearest_year(&s, 2000, 5), None);
    }

    #[test]
    fn latest_year_reads_back_from_the_origin_only() {
        let s: ByYear = [(1994, 0.0), (1996, 1.0), (1999, 2.0), (2001, 3.0)].into();
        assert_eq!(latest_entry(&s, 2000, 5), Some((1999, 2.0)));
        assert_eq!(latest_year(&s, 2001, 5), Some(3.0));
        let s: ByYear = [(1994, 0.0), (2001, 3.0)].into();
        assert_eq!(latest_year(&s, 2000, 5), None);
        let s: ByYear = [(1995, 1.0)].into();
        assert_eq!(latest_year(&s, 2000, 5), Some(1.0));
    }

    #[test]
    fn bounded_csv_counts_quoted_newlines_and_read_ahead() {
        let path = Path::new("input.csv");
        let mut row = StringRecord::new();
        let text = b"a,b\n1,\"x\ny\"\n2,z";
        let mut csv = Csv::with_limits(&text[..], path, text.len() as u64, 8).unwrap();
        assert!(csv.next(&mut row).unwrap());
        assert_eq!(row.get(1), Some("x\ny"));
        assert!(csv.next(&mut row).unwrap());
        assert_eq!(row.get(1), Some("z"));
        assert!(!csv.next(&mut row).unwrap());

        let mut csv = Csv::with_limits(&text[..], path, 64, 7).unwrap();
        let error = csv.next(&mut row).unwrap_err();
        assert!(error.contains("CSV record exceeds 7 bytes"), "{error}");
    }

    #[test]
    fn bounded_csv_rejects_input_over_budget_after_complete_rows() {
        let text = b"a\n1\n2\n3\n";
        let mut csv = Csv::with_limits(&text[..], Path::new("input.csv"), 6, 4).unwrap();
        let mut row = StringRecord::new();
        assert!(csv.next(&mut row).unwrap());
        assert!(csv.next(&mut row).unwrap());
        let error = csv.next(&mut row).unwrap_err();
        assert!(error.contains("expanded CSV exceeds 6 bytes"), "{error}");
    }

    #[test]
    fn csv_skips_blank_lines_and_reads_short_rows_as_empty() {
        let text = "\u{feff}a,b,a\n1,2,3\n\n4\n";
        let mut csv = Csv::new(text.as_bytes(), Path::new("t.csv")).unwrap();
        let (a, b) = (csv.col("a").unwrap(), csv.col("b").unwrap());
        let mut row = StringRecord::new();
        let mut got = Vec::new();
        while csv.next(&mut row).unwrap() {
            got.push((cell(&row, a).to_owned(), cell(&row, b).to_owned()));
        }
        assert_eq!(
            got,
            [("3".into(), "2".into()), (String::new(), String::new())]
        );
    }
}
