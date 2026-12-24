//! Single-band GeoTIFF of Float32, Float64, Int16 or Byte samples read by row windows as Float32,
//! georeferenced as GDAL reads it: the affine transform from ModelTransformation or from
//! ModelTiepoint and ModelPixelScale, nodata from the GDAL_NODATA tag. Chunks (tiles or strips) are
//! uncompressed, LZW or deflate, without predictor, with the floating point predictor or, for
//! integers, with the horizontal one.

use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use tiff::TiffError;
use tiff::decoder::{ChunkType, Decoder};
use tiff::tags::{ByteOrder, Tag};

/// GTRasterTypeGeoKey, and its value for rasters whose tiepoints mark pixel centres.
const RASTER_TYPE_KEY: u16 = 1025;
const PIXEL_IS_POINT: u16 = 2;
const UNSIGNED: u16 = 1;
const SIGNED: u16 = 2;
const IEEE_FLOAT: u16 = 3;
const HORIZONTAL_PREDICTOR: u16 = 2;
const FLOATING_POINT_PREDICTOR: u16 = 3;

// The full 21,600 × 10,800 ETOPO band used by Elevation::open takes about 890 MiB.
const MAX_WINDOW_BYTES: usize = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Compression {
    None,
    Lzw,
    Deflate,
}

/// How a band stores a value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sample {
    F32,
    F64,
    I16,
    U8,
}

impl Sample {
    fn bytes(self) -> usize {
        match self {
            Sample::F64 => 8,
            Sample::F32 => 4,
            Sample::I16 => 2,
            Sample::U8 => 1,
        }
    }

    /// The value of its bytes, most significant first.
    fn value(self, b: &[u8]) -> f32 {
        match self {
            Sample::F32 => f32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            Sample::F64 => {
                f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32
            }
            Sample::I16 => f32::from(i16::from_be_bytes([b[0], b[1]])),
            Sample::U8 => f32::from(b[0]),
        }
    }
}

/// The predictor a chunk's rows were stored with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Predictor {
    None,
    Horizontal,
    Float,
}

/// An open GeoTIFF; `transform` is `(a, b, c, d, e, f)` in rasterio's order, mapping
/// (col, row) to `(a * col + b * row + c, d * col + e * row + f)`.
pub struct Raster<R: Read + Seek> {
    decoder: Decoder<R>,
    origin: String,
    pub width: usize,
    pub height: usize,
    pub transform: [f64; 6],
    pub nodata: Option<f64>,
    compression: Compression,
    sample: Sample,
    predictor: Predictor,
    little_endian: bool,
    chunk_width: usize,
    chunk_height: usize,
    tiled: bool,
    offsets: Vec<u64>,
    lengths: Vec<u64>,
}

/// Opens the GeoTIFF at `path`.
pub fn open(path: &Path) -> Result<Raster<BufReader<File>>, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Raster::new(BufReader::new(file), path.display().to_string())
}

/// Opens a GeoTIFF held in memory (a zip member); `origin` names it in errors.
pub fn from_bytes(bytes: Vec<u8>, origin: &str) -> Result<Raster<Cursor<Vec<u8>>>, String> {
    Raster::new(Cursor::new(bytes), origin.to_owned())
}

impl<R: Read + Seek> Raster<R> {
    fn new(reader: R, origin: String) -> Result<Self, String> {
        let fail = |e: TiffError| format!("{origin}: {e}");
        let mut decoder = Decoder::new(reader).map_err(fail)?;
        let (width, height) = decoder.dimensions().map_err(fail)?;
        let number = |d: &mut Decoder<R>, tag: Tag, default: u16| {
            d.find_tag_unsigned::<u16>(tag)
                .map(|v| v.unwrap_or(default))
                .map_err(fail)
        };
        let format = (
            number(&mut decoder, Tag::SamplesPerPixel, 1)?,
            number(&mut decoder, Tag::BitsPerSample, 1)?,
            number(&mut decoder, Tag::SampleFormat, 1)?,
        );
        let sample = match format {
            (1, 32, IEEE_FLOAT) => Sample::F32,
            (1, 64, IEEE_FLOAT) => Sample::F64,
            (1, 16, SIGNED) => Sample::I16,
            (1, 8, UNSIGNED) => Sample::U8,
            _ => {
                return Err(format!(
                    "{origin}: not a single-band Float32, Float64, Int16 or Byte raster"
                ));
            }
        };
        let float = matches!(sample, Sample::F32 | Sample::F64);
        let predictor = match number(&mut decoder, Tag::Predictor, 1)? {
            1 => Predictor::None,
            FLOATING_POINT_PREDICTOR if float => Predictor::Float,
            HORIZONTAL_PREDICTOR if !float => Predictor::Horizontal,
            p => return Err(format!("{origin}: predictor {p} is not supported")),
        };
        let compression = match number(&mut decoder, Tag::Compression, 1)? {
            1 => Compression::None,
            5 => Compression::Lzw,
            8 | 32946 => Compression::Deflate,
            c => return Err(format!("{origin}: compression {c} is not supported")),
        };
        let transform = geotransform(&mut decoder).map_err(|e| format!("{origin}: {e}"))?;
        let nodata = match decoder.find_tag(Tag::GdalNodata).map_err(fail)? {
            None => None,
            Some(v) => {
                let text = v.into_string().map_err(fail)?;
                let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                Some(
                    text.parse::<f64>()
                        .map_err(|e| format!("{origin}: GDAL_NODATA {text:?}: {e}"))?,
                )
            }
        };
        let tiled = decoder.get_chunk_type() == ChunkType::Tile;
        let (chunk_width, chunk_height) = decoder.chunk_dimensions();
        let (offsets, lengths) = if tiled {
            (Tag::TileOffsets, Tag::TileByteCounts)
        } else {
            (Tag::StripOffsets, Tag::StripByteCounts)
        };
        let mut chunks = |tag: Tag| {
            decoder
                .find_tag_unsigned_vec::<u64>(tag)
                .map_err(fail)?
                .ok_or_else(|| format!("{origin}: no {tag:?}"))
        };
        let (offsets, lengths) = (chunks(offsets)?, chunks(lengths)?);
        let little_endian = decoder.byte_order() == ByteOrder::LittleEndian;
        Ok(Raster {
            decoder,
            origin,
            width: width as usize,
            height: height as usize,
            transform,
            nodata,
            compression,
            sample,
            predictor,
            little_endian,
            chunk_width: if tiled {
                chunk_width as usize
            } else {
                width as usize
            },
            chunk_height: chunk_height as usize,
            tiled,
            offsets,
            lengths,
        })
    }

    /// Rows `row0 .. row0 + rows` of the band, row-major, reading only the chunks they cross.
    /// The returned Float32 buffer is limited to 1 GiB per window.
    pub fn window(&mut self, row0: usize, rows: usize) -> Result<Vec<f32>, String> {
        let end = row0
            .checked_add(rows)
            .ok_or_else(|| format!("{}: row range overflows ({row0} + {rows})", self.origin))?;
        if end > self.height {
            return Err(format!(
                "{}: rows {row0}..{end} outside {} rows",
                self.origin, self.height
            ));
        }
        if rows == 0 {
            return Ok(Vec::new());
        }
        let bytes = rows
            .checked_mul(self.width)
            .and_then(|n| n.checked_mul(size_of::<f32>()))
            .filter(|&bytes| bytes <= MAX_WINDOW_BYTES)
            .ok_or_else(|| {
                format!(
                    "{}: Float32 window ({} columns by {rows} rows) exceeds {MAX_WINDOW_BYTES} bytes",
                    self.origin, self.width
                )
            })?;
        let len = bytes / size_of::<f32>();
        let mut out = Vec::new();
        out.try_reserve_exact(len)
            .map_err(|e| format!("{}: cannot allocate {bytes}-byte window: {e}", self.origin))?;
        out.resize(len, 0.0f32);

        let across = self.width.div_ceil(self.chunk_width);
        for chunk_row in row0 / self.chunk_height..=(end - 1) / self.chunk_height {
            let top = chunk_row * self.chunk_height;
            // A tile always holds full chunk rows; the last strip holds only the image's rows.
            let held = if self.tiled {
                self.chunk_height
            } else {
                self.chunk_height.min(self.height - top)
            };
            for chunk_col in 0..across {
                let values = self.chunk(chunk_row * across + chunk_col, held)?;
                let left = chunk_col * self.chunk_width;
                let used = self.chunk_width.min(self.width - left);
                for r in top.max(row0)..top.saturating_add(held).min(end) {
                    let src = (r - top) * self.chunk_width;
                    let dst = (r - row0) * self.width + left;
                    out[dst..dst + used].copy_from_slice(&values[src..src + used]);
                }
            }
        }
        Ok(out)
    }

    /// The values of chunk `index`, `rows` full chunk rows.
    fn chunk(&mut self, index: usize, rows: usize) -> Result<Vec<f32>, String> {
        let fail = |e: &dyn std::fmt::Display| format!("{} chunk {index}: {e}", self.origin);
        let row_bytes = self
            .chunk_width
            .checked_mul(self.sample.bytes())
            .ok_or_else(|| fail(&"chunk row byte count overflow"))?;
        let expected = rows
            .checked_mul(row_bytes)
            .ok_or_else(|| fail(&"chunk byte count overflow"))?;
        let (Some(&offset), Some(&length)) = (self.offsets.get(index), self.lengths.get(index))
        else {
            return Err(fail(&"missing from the chunk offsets"));
        };
        let reader = self.decoder.inner();
        let reader_len = reader.seek(SeekFrom::End(0)).map_err(|e| fail(&e))?;
        if offset
            .checked_add(length)
            .is_none_or(|end| end > reader_len)
        {
            return Err(fail(&"encoded chunk extends past the end of the TIFF"));
        }
        // The end-of-file check above bounds the allocation by the file size.
        let length = usize::try_from(length).map_err(|e| fail(&e))?;
        let mut encoded = Vec::new();
        encoded.try_reserve_exact(length).map_err(|e| fail(&e))?;
        encoded.resize(length, 0);
        reader
            .seek(SeekFrom::Start(offset))
            .and_then(|_| reader.read_exact(&mut encoded))
            .map_err(|e| fail(&e))?;
        let mut bytes = decode(self.compression, encoded, expected).map_err(|e| fail(&e))?;
        let (sample, size) = (self.sample, self.sample.bytes());
        if self.predictor == Predictor::Float {
            return Ok(bytes
                .chunks_exact_mut(row_bytes)
                .flat_map(|row| undo_float_predictor(row, sample))
                .collect());
        }
        if self.little_endian {
            bytes.chunks_exact_mut(size).for_each(<[u8]>::reverse);
        }
        if self.predictor == Predictor::Horizontal {
            bytes
                .chunks_exact_mut(row_bytes)
                .for_each(|row| undo_horizontal_predictor(row, size));
        }
        Ok(bytes.chunks_exact(size).map(|b| sample.value(b)).collect())
    }
}

/// The decompressed bytes of one chunk. An LZW chunk may end without its end-of-information code,
/// as libtiff accepts.
fn decode(
    compression: Compression,
    mut encoded: Vec<u8>,
    expected: usize,
) -> Result<Vec<u8>, String> {
    // Output past `expected` is dropped, as libtiff does; only a short chunk is an error.
    let limit = expected;
    let bytes = match compression {
        Compression::None => {
            encoded.truncate(expected);
            encoded
        }
        Compression::Lzw => {
            use weezl::LzwStatus;

            let mut decoder =
                weezl::decode::Decoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8);
            let mut input = encoded.as_slice();
            let mut out = Vec::new();
            while out.len() < limit {
                let start = out.len();
                out.resize(start + (limit - start).min(4096), 0);
                let decoded = decoder.decode_bytes(input, &mut out[start..]);
                input = &input[decoded.consumed_in..];
                out.truncate(start + decoded.consumed_out);
                match decoded.status.map_err(|e| e.to_string())? {
                    LzwStatus::Ok => {}
                    LzwStatus::Done | LzwStatus::NoProgress => break,
                }
            }
            out
        }
        Compression::Deflate => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&encoded[..])
                .take(limit as u64)
                .read_to_end(&mut out)
                .map_err(|e| e.to_string())?;
            out
        }
    };
    if bytes.len() < expected {
        return Err(format!("{} bytes, {expected} expected", bytes.len()));
    }
    Ok(bytes)
}

/// Undoes the horizontal predictor on one row of big-endian integers of one or two bytes: each was
/// stored as its difference from the one before, wrapping.
fn undo_horizontal_predictor(row: &mut [u8], size: usize) {
    let mut sum = 0i16;
    for b in row.chunks_exact_mut(size) {
        if let [high, low] = b {
            sum = sum.wrapping_add(i16::from_be_bytes([*high, *low]));
            [*high, *low] = sum.to_be_bytes();
        } else {
            sum = i16::from((sum as u8).wrapping_add(b[0]));
            b[0] = sum as u8;
        }
    }
}

/// The values of one row stored with the floating point predictor (Adobe Photoshop TIFF
/// Technical Note 3): the bytes are differenced across the row, after the values' bytes were
/// regrouped most significant first, whatever the file's byte order.
fn undo_float_predictor(row: &mut [u8], sample: Sample) -> Vec<f32> {
    for i in 1..row.len() {
        row[i] = row[i].wrapping_add(row[i - 1]);
    }
    let size = sample.bytes();
    let n = row.len() / size;
    let mut b = [0; 8];
    (0..n)
        .map(|i| {
            for (k, x) in b[..size].iter_mut().enumerate() {
                *x = row[k * n + i];
            }
            sample.value(&b)
        })
        .collect()
}

/// GDAL's geotransform of a north-up GeoTIFF, in rasterio's order.
fn geotransform<R: Read + Seek>(decoder: &mut Decoder<R>) -> Result<[f64; 6], String> {
    let tag = |d: &mut Decoder<R>, t: Tag| d.find_tag(t).map_err(|e| e.to_string());
    if let Some(keys) = tag(decoder, Tag::GeoKeyDirectoryTag)? {
        let keys = keys.into_u16_vec().map_err(|e| e.to_string())?;
        let point = keys
            .get(4..)
            .unwrap_or_default()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|k| k[0] == RASTER_TYPE_KEY && k[1] == 0 && k[3] == PIXEL_IS_POINT);
        if point {
            return Err("PixelIsPoint rasters are not supported".into());
        }
    }
    let transformation = tag(decoder, Tag::ModelTransformationTag)?;
    let tie = tag(decoder, Tag::ModelTiepointTag)?;
    let scale = tag(decoder, Tag::ModelPixelScaleTag)?;
    let (tie, scale) = match (transformation, tie, scale) {
        (Some(m), None, None) => {
            let m = m.into_f64_vec().map_err(|e| e.to_string())?;
            if m.len() != 16 {
                return Err(format!("ModelTransformation has {} values", m.len()));
            }
            if m[1] != 0.0 || m[4] != 0.0 {
                return Err("rotated rasters are not supported".into());
            }
            return Ok([m[0], m[1], m[3], m[4], m[5], m[7]]);
        }
        (None, Some(tie), Some(scale)) => (tie, scale),
        (Some(_), _, _) => {
            return Err("both ModelTransformation and ModelTiepoint or ModelPixelScale".into());
        }
        _ => return Err("no ModelTransformation, or ModelTiepoint and ModelPixelScale".into()),
    };
    let tie = tie.into_f64_vec().map_err(|e| e.to_string())?;
    let scale = scale.into_f64_vec().map_err(|e| e.to_string())?;
    if tie.len() != 6 || scale.len() < 2 {
        return Err(format!(
            "{} tiepoint and {} pixel scale values; one tiepoint expected",
            tie.len(),
            scale.len()
        ));
    }
    let (a, e) = (scale[0], -scale[1]);
    Ok([a, 0.0, tie[3] - tie[0] * a, 0.0, e, tie[4] - tie[1] * e])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tiff::encoder::{TiffEncoder, colortype::Gray32Float};

    fn striped(width: u32, height: u32, values: &[f32]) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        let mut tiff = TiffEncoder::new(&mut bytes).unwrap();
        let mut image = tiff.new_image::<Gray32Float>(width, height).unwrap();
        image.rows_per_strip(2).unwrap();
        let dir = image.encoder();
        dir.write_tag(Tag::ModelPixelScaleTag, &[0.5f64, 0.25, 0.0][..])
            .unwrap();
        dir.write_tag(
            Tag::ModelTiepointTag,
            &[0.0f64, 0.0, 0.0, -10.0, 20.0, 0.0][..],
        )
        .unwrap();
        dir.write_tag(Tag::GdalNodata, "-9").unwrap();
        image.write_data(values).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn windows_cross_strips_and_georeference_follows_gdal() {
        let values: Vec<f32> = (0..15).map(|v| v as f32).collect();
        let mut r = from_bytes(striped(3, 5, &values), "t.tif").unwrap();
        assert_eq!((r.width, r.height), (3, 5));
        assert_eq!(r.transform, [0.5, 0.0, -10.0, 0.0, -0.25, 20.0]);
        assert_eq!(r.nodata, Some(-9.0));
        assert_eq!(r.window(1, 3).unwrap(), values[3..12]);
        assert_eq!(r.window(4, 1).unwrap(), values[12..15]);
        assert!(r.window(5, 0).unwrap().is_empty());
        assert!(r.window(4, 2).is_err());
        assert!(r.window(usize::MAX, 1).unwrap_err().contains("overflows"));
    }

    /// Every sample type the reader takes, with the predictors libtiff writes them with.
    #[test]
    fn doubles_and_integers_read_as_float32() {
        use tiff::encoder::colortype::{ColorType, Gray8, Gray64Float, GrayI16};
        use tiff::encoder::{Compression, TiffValue};
        use tiff::tags::Predictor;

        fn read<C: ColorType>(values: &[C::Inner], predictor: Predictor) -> Vec<f32>
        where
            [C::Inner]: TiffValue,
        {
            let mut bytes = Cursor::new(Vec::new());
            let mut tiff = TiffEncoder::new(&mut bytes)
                .unwrap()
                .with_compression(Compression::Uncompressed)
                .with_predictor(predictor);
            let mut image = tiff.new_image::<C>(3, 4).unwrap();
            image.rows_per_strip(2).unwrap();
            let dir = image.encoder();
            dir.write_tag(Tag::ModelPixelScaleTag, &[1.0f64, 1.0, 0.0][..])
                .unwrap();
            dir.write_tag(Tag::ModelTiepointTag, &[0.0f64; 6][..])
                .unwrap();
            image.write_data(values).unwrap();
            let mut r = from_bytes(bytes.into_inner(), "t.tif").unwrap();
            r.window(1, 3).unwrap()
        }

        let doubles: Vec<f64> = (0..12).map(|v| f64::from(v) * 0.1 - 200.0).collect();
        let want: Vec<f32> = doubles[3..].iter().map(|&v| v as f32).collect();
        assert_eq!(read::<Gray64Float>(&doubles, Predictor::None), want);
        // class codes with nodata, and steps past the byte and the sign
        let codes: Vec<i16> = vec![10, 30, -200, 11, 21, 30, 32767, -32768, 255, 256, -1, 23];
        let want: Vec<f32> = codes[3..].iter().map(|&v| f32::from(v)).collect();
        for p in [Predictor::None, Predictor::Horizontal] {
            assert_eq!(read::<GrayI16>(&codes, p), want, "{p:?}");
        }
        let bytes: Vec<u8> = vec![0, 255, 1, 128, 127, 30, 0, 0, 255, 7, 6, 5];
        let want: Vec<f32> = bytes[3..].iter().map(|&v| f32::from(v)).collect();
        for p in [Predictor::None, Predictor::Horizontal] {
            assert_eq!(read::<Gray8>(&bytes, p), want, "{p:?}");
        }
    }

    #[test]
    fn oversized_windows_are_rejected() {
        let mut r = from_bytes(striped(1, 1, &[0.0]), "wide.tif").unwrap();
        for width in [MAX_WINDOW_BYTES / size_of::<f32>() + 1, usize::MAX] {
            r.width = width;
            let err = r.window(0, 1).unwrap_err();
            assert!(err.contains("wide.tif: Float32 window") && err.contains("exceeds"));
        }
    }

    #[test]
    fn window_rejects_a_chunk_past_the_end_of_a_truncated_file() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(&striped(3, 5, &[0.0; 15])).unwrap();
        let mut raster = open(file.path()).unwrap();
        file.as_file().set_len(raster.offsets[0]).unwrap();

        let err = raster.window(0, 1).unwrap_err();
        assert!(
            err.ends_with("chunk 0: encoded chunk extends past the end of the TIFF"),
            "{err}"
        );
    }

    /// The bytes of one row of float32 values under the floating point predictor.
    fn float_predicted(row: &[f32]) -> Vec<u8> {
        let n = row.len();
        let mut out = vec![0u8; 4 * n];
        for (i, v) in row.iter().enumerate() {
            for (k, b) in v.to_be_bytes().into_iter().enumerate() {
                out[k * n + i] = b;
            }
        }
        for i in (1..out.len()).rev() {
            out[i] = out[i].wrapping_sub(out[i - 1]);
        }
        out
    }

    /// A little-endian TIFF of one Float32 band; `tile` sets tiles (else one strip per row),
    /// `predict` stores rows with the floating point predictor, and `extra` adds
    /// `(tag, type, count, value bytes)` entries.
    fn hand_built(
        width: u32,
        height: u32,
        tile: Option<(u32, u32)>,
        (deflate, predict): (bool, bool),
        values: &[f32],
        extra: &[(u16, u16, u32, Vec<u8>)],
    ) -> Vec<u8> {
        let (cw, ch) = tile.unwrap_or((width, 1));
        let (across, down) = (width.div_ceil(cw), height.div_ceil(ch));
        let mut chunks = Vec::new();
        for r in 0..down {
            for c in 0..across {
                let mut raw = Vec::new();
                for y in r * ch..(r + 1) * ch {
                    let row: Vec<f32> = (c * cw..(c + 1) * cw)
                        .map(|x| {
                            if x < width && y < height {
                                values[(y * width + x) as usize]
                            } else {
                                -1.0
                            }
                        })
                        .collect();
                    if predict {
                        raw.extend(float_predicted(&row));
                    } else {
                        raw.extend(row.iter().flat_map(|v| v.to_le_bytes()));
                    }
                }
                if deflate {
                    let mut z =
                        flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                    z.write_all(&raw).unwrap();
                    raw = z.finish().unwrap();
                }
                chunks.push(raw);
            }
        }
        let mut out = b"II*\0\0\0\0\0".to_vec();
        let mut offsets = Vec::new();
        for c in &chunks {
            offsets.push(out.len() as u32);
            out.extend(c);
        }
        let long = |v: &[u32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        let short = |v: u16| v.to_le_bytes().to_vec();
        let (offsets_tag, counts_tag) = if tile.is_some() {
            (324, 325)
        } else {
            (273, 279)
        };
        let counts: Vec<u32> = chunks.iter().map(|c| c.len() as u32).collect();
        let mut entries = vec![
            (256, 4, 1, long(&[width])),
            (257, 4, 1, long(&[height])),
            (258, 3, 1, short(32)),
            (259, 3, 1, short(if deflate { 8 } else { 1 })),
            (262, 3, 1, short(1)),
            (277, 3, 1, short(1)),
            (317, 3, 1, short(if predict { 3 } else { 1 })),
            (339, 3, 1, short(3)),
            (offsets_tag, 4, offsets.len() as u32, long(&offsets)),
            (counts_tag, 4, counts.len() as u32, long(&counts)),
        ];
        match tile {
            Some((w, h)) => {
                entries.push((322, 4, 1, long(&[w])));
                entries.push((323, 4, 1, long(&[h])));
            }
            None => entries.push((278, 4, 1, long(&[1]))),
        }
        entries.extend(extra.iter().cloned());
        entries.sort_by_key(|e| e.0);
        // Values longer than four bytes go before the IFD.
        let mut fields = Vec::new();
        for (tag, kind, count, bytes) in entries {
            let value = if bytes.len() > 4 {
                let at = out.len() as u32;
                out.extend(&bytes);
                at.to_le_bytes().to_vec()
            } else {
                let mut b = bytes.clone();
                b.resize(4, 0);
                b
            };
            fields.push((tag, kind, count, value));
        }
        let ifd = out.len() as u32;
        out[4..8].copy_from_slice(&ifd.to_le_bytes());
        out.extend((fields.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in fields {
            out.extend(tag.to_le_bytes());
            out.extend(kind.to_le_bytes());
            out.extend(count.to_le_bytes());
            out.extend(value);
        }
        out.extend(0u32.to_le_bytes());
        out
    }

    fn doubles(v: &[f64]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    fn georef() -> Vec<(u16, u16, u32, Vec<u8>)> {
        vec![
            (33550, 12, 3, doubles(&[2.0, 3.0, 0.0])),
            (33922, 12, 6, doubles(&[0.0, 0.0, 0.0, 100.0, 50.0, 0.0])),
        ]
    }

    #[test]
    fn tiled_windows_copy_edge_tiles_without_their_padding() {
        let values: Vec<f32> = (0..25).map(|v| v as f32).collect();
        for deflate in [false, true] {
            let bytes = hand_built(5, 5, Some((3, 3)), (deflate, false), &values, &georef());
            let mut r = from_bytes(bytes, "tiled.tif").unwrap();
            assert_eq!(r.transform, [2.0, 0.0, 100.0, 0.0, -3.0, 50.0]);
            assert_eq!(r.window(0, 5).unwrap(), values);
            assert_eq!(r.window(2, 2).unwrap(), values[10..20]);
            assert_eq!(r.window(4, 1).unwrap(), values[20..25]);
        }
    }

    #[test]
    fn model_transformation_gives_the_transform() {
        let mut m = [0.0; 16];
        (m[0], m[3], m[5], m[7], m[15]) = (0.5, -180.0, -0.25, 90.0, 1.0);
        let extra = [(34264, 12, 16, doubles(&m))];
        let r = from_bytes(
            hand_built(2, 2, None, (false, false), &[0.0; 4], &extra),
            "t",
        )
        .unwrap();
        assert_eq!(r.transform, [0.5, 0.0, -180.0, 0.0, -0.25, 90.0]);
    }

    fn rejected(extra: &[(u16, u16, u32, Vec<u8>)]) -> String {
        let mut tags = georef();
        tags.retain(|t| extra.iter().all(|e| e.0 != t.0));
        tags.extend(extra.iter().cloned());
        let bytes = hand_built(2, 2, None, (false, false), &[0.0; 4], &tags);
        from_bytes(bytes, "t").err().unwrap()
    }

    #[test]
    fn unsupported_rasters_are_rejected() {
        let point = [1u16, 1, 0, 1, 1025, 0, 1, 2];
        let point: Vec<u8> = point.iter().flat_map(|v| v.to_le_bytes()).collect();
        assert!(rejected(&[(34735, 3, 8, point)]).contains("PixelIsPoint"));
        assert!(rejected(&[(317, 3, 1, 2u16.to_le_bytes().to_vec())]).contains("predictor 2"));
        assert!(rejected(&[(339, 3, 1, 1u16.to_le_bytes().to_vec())]).contains("Float32"));
        let mut m = [0.0; 16];
        (m[0], m[1], m[5], m[15]) = (1.0, 0.1, -1.0, 1.0);
        assert!(rejected(&[(34264, 12, 16, doubles(&m))]).contains("both"));
        let rotated = hand_built(
            2,
            2,
            None,
            (false, false),
            &[0.0; 4],
            &[(34264, 12, 16, doubles(&m))],
        );
        assert!(from_bytes(rotated, "t").err().unwrap().contains("rotated"));
    }

    /// The same TIFF in big-endian (MM) byte order: header, IFD and tag values swapped. Chunks
    /// are left as they are, which is right for floating point predicted rows only: those store
    /// each value's bytes most significant first in either order.
    fn big_endian(le: &[u8]) -> Vec<u8> {
        let mut out = le.to_vec();
        let u16_at = |b: &[u8], i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let u32_at = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        out[..4].copy_from_slice(b"MM\0*");
        let ifd = u32_at(le, 4) as usize;
        out[4..8].copy_from_slice(&(ifd as u32).to_be_bytes());
        let n = u16_at(le, ifd) as usize;
        out[ifd..ifd + 2].copy_from_slice(&(n as u16).to_be_bytes());
        for e in 0..n {
            let at = ifd + 2 + 12 * e;
            let (kind, count) = (u16_at(le, at + 2), u32_at(le, at + 4) as usize);
            let size = match kind {
                3 => 2,
                4 => 4,
                12 => 8,
                k => panic!("tag type {k}"),
            };
            for i in [at, at + 2] {
                out[i..i + 2].reverse();
            }
            out[at + 4..at + 8].reverse();
            let values = if size * count > 4 {
                out[at + 8..at + 12].reverse();
                u32_at(le, at + 8) as usize
            } else {
                at + 8
            };
            for k in 0..count {
                out[values + k * size..values + (k + 1) * size].reverse();
            }
        }
        let next = ifd + 2 + 12 * n;
        out[next..next + 4].reverse();
        out
    }

    #[test]
    fn floating_point_predictor_rows_decode_from_a_big_endian_file() {
        let values: Vec<f32> = (0..40).map(|v| (v as f32 - 20.0) * 0.731).collect();
        for tile in [Some((4, 3)), None] {
            let le = hand_built(8, 5, tile, (true, true), &values, &georef());
            let mut r = from_bytes(big_endian(&le), "big.tif").unwrap();
            assert_eq!(r.transform, from_bytes(le, "little.tif").unwrap().transform);
            let got = r.window(0, 5).unwrap();
            let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&got), bits(&values), "tile {tile:?}");
        }
    }

    #[test]
    fn floating_point_predictor_rows_decode_in_tiles_and_strips() {
        let values: Vec<f32> = (0..35)
            .map(|v| (v as f32 - 17.0) * 123.456 + 1e-3 * (v * v) as f32)
            .chain([f32::MIN_POSITIVE, -0.0, f32::MAX, -99999.0, 8848.0])
            .collect();
        for tile in [Some((4, 3)), None] {
            for deflate in [false, true] {
                let bytes = hand_built(8, 5, tile, (deflate, true), &values, &georef());
                let mut r = from_bytes(bytes, "predicted.tif").unwrap();
                let got = r.window(0, 5).unwrap();
                let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                assert_eq!(bits(&got), bits(&values), "tile {tile:?} deflate {deflate}");
            }
        }
    }

    #[test]
    fn lzw_and_deflate_chunks_decode() {
        let raw: Vec<u8> = (0..4096u32).flat_map(|v| (v % 7).to_le_bytes()).collect();
        let lzw = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            .encode(&raw)
            .unwrap();
        let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        zlib.write_all(&raw).unwrap();
        let deflate = zlib.finish().unwrap();
        for (compression, encoded) in [(Compression::Lzw, lzw), (Compression::Deflate, deflate)] {
            assert_eq!(
                decode(compression, encoded.clone(), raw.len()).unwrap(),
                raw
            );
            assert_eq!(
                decode(compression, encoded.clone(), raw.len() + 4).unwrap_err(),
                "16384 bytes, 16388 expected"
            );
            assert_eq!(decode(compression, encoded, 4).unwrap(), raw[..4].to_vec());
        }
    }

    #[test]
    fn lzw_chunk_without_end_code_still_decodes() {
        let raw = [1, 2, 3, 4];
        let mut encoded = weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
            .encode(&raw)
            .unwrap();
        // Removing the final byte leaves the clear code and all four literals intact.
        encoded.pop();
        assert_eq!(decode(Compression::Lzw, encoded, raw.len()).unwrap(), raw);
    }
}
