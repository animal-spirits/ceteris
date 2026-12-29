//! Canonical state encoding, state hashes and content-addressed snapshots
//! (Sections 4.1, 14.3; ADR 0002).

use rayon::prelude::*;
use std::collections::BTreeMap;
#[expect(
    clippy::disallowed_types,
    reason = "keyed lookup only, never iterated (ADR 0097)"
)]
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

const MAGIC: &[u8; 4] = b"CETS";
/// 2: ledger accounts carry their kind and wide balances are `i128` (ADR 0106). 3: worlds
/// carry their parameters and name their network.
const FORMAT: u32 = 3;
const ZSTD_LEVEL: i32 = 1;
const ZSTD_FRAME: usize = 4 << 20;

pub type Hash = [u8; 32];

pub trait Encode {
    fn encode(&self, e: &mut Encoder);
}

pub trait Decode: Sized {
    fn decode(d: &mut Decoder) -> Result<Self, DecodeError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError(pub String);

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "snapshot decode: {}", self.0)
    }
}

impl std::error::Error for DecodeError {}

/// Little-endian, floats by bit pattern, slices length-prefixed.
#[derive(Default)]
pub struct Encoder {
    /// What comes before `buf`, in order: a slice of [`LONG`] numbers or more is a part of its own, written on every core.
    done: Vec<Vec<u8>>,
    buf: Vec<u8>,
}

/// Numbers from which a slice is written in parallel.
const LONG: usize = 1 << 14;
/// Items that [`Encoder::each`] writes as one task.
const EACH: usize = 1 << 11;

impl Encoder {
    pub fn into_bytes(self) -> Vec<u8> {
        if self.done.is_empty() {
            return self.buf;
        }
        self.into_parts().concat()
    }
    fn into_parts(mut self) -> Vec<Vec<u8>> {
        self.done.push(self.buf);
        self.done
    }
    fn numbers<const N: usize>(&mut self, n: usize, bytes: impl Fn(usize) -> [u8; N] + Sync) {
        self.count(n);
        if n < LONG {
            (0..n).for_each(|i| self.buf.extend_from_slice(&bytes(i)));
            return;
        }
        self.done.push(std::mem::take(&mut self.buf));
        let part: Vec<[u8; N]> = (0..n)
            .into_par_iter()
            .with_min_len(LONG)
            .map(&bytes)
            .collect();
        self.done.push(part.into_flattened());
    }
    /// The bytes of `each(0)` to `each(n - 1)` one after another, written on every core.
    pub fn each(&mut self, n: usize, each: impl Fn(usize, &mut Self) + Sync) {
        if n < EACH {
            (0..n).for_each(|i| each(i, self));
            return;
        }
        let parts: Vec<Self> = (0..n.div_ceil(EACH))
            .into_par_iter()
            .map(|block| {
                let mut e = Self::default();
                (block * EACH..n.min((block + 1) * EACH)).for_each(|i| each(i, &mut e));
                e
            })
            .collect();
        self.done.push(std::mem::take(&mut self.buf));
        self.done
            .extend(parts.into_iter().flat_map(Self::into_parts));
    }
    /// [`Encoder::f64s`] of `n` numbers, number i being `v(i)`.
    pub fn f64s_by(&mut self, n: usize, v: impl Fn(usize) -> f64 + Sync) {
        self.numbers(n, |i| v(i).to_bits().to_le_bytes());
    }
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i128(&mut self, v: i128) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    pub fn count(&mut self, n: usize) {
        self.u32(u32::try_from(n).expect("slice too long to encode"));
    }
    pub fn u32s(&mut self, vs: &[u32]) {
        self.numbers(vs.len(), |i| vs[i].to_le_bytes());
    }
    pub fn i64s(&mut self, vs: &[i64]) {
        self.numbers(vs.len(), |i| vs[i].to_le_bytes());
    }
    pub fn f64s(&mut self, vs: &[f64]) {
        self.f64s_by(vs.len(), |i| vs[i]);
    }
    pub fn bools(&mut self, vs: &[bool]) {
        self.count(vs.len());
        self.buf.extend(vs.iter().map(|&v| u8::from(v)));
    }
}

pub struct Decoder<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub fn at_end(&self) -> bool {
        self.pos == self.buf.len()
    }

    /// The next length prefix, without consuming it.
    pub fn peek_count(&self) -> Result<usize, DecodeError> {
        let bytes = self
            .buf
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| DecodeError(format!("truncated at byte {}", self.pos)))?;
        Ok(u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
    }

    pub fn finish(self) -> Result<(), DecodeError> {
        if self.pos == self.buf.len() {
            Ok(())
        } else {
            Err(DecodeError(format!(
                "{} trailing bytes",
                self.buf.len() - self.pos
            )))
        }
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let end = self.pos + N;
        let bytes = self
            .buf
            .get(self.pos..end)
            .ok_or_else(|| DecodeError(format!("truncated at byte {}", self.pos)))?;
        self.pos = end;
        Ok(bytes.try_into().unwrap())
    }

    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take::<1>()?[0])
    }
    pub fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.take()?))
    }
    pub fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    pub fn i64(&mut self) -> Result<i64, DecodeError> {
        Ok(i64::from_le_bytes(self.take()?))
    }
    pub fn i128(&mut self) -> Result<i128, DecodeError> {
        Ok(i128::from_le_bytes(self.take()?))
    }
    pub fn f64(&mut self) -> Result<f64, DecodeError> {
        Ok(f64::from_bits(u64::from_le_bytes(self.take()?)))
    }
    pub fn count(&mut self) -> Result<usize, DecodeError> {
        Ok(self.u32()? as usize)
    }
    pub fn u32s(&mut self) -> Result<Vec<u32>, DecodeError> {
        (0..self.count()?).map(|_| self.u32()).collect()
    }
    pub fn i64s(&mut self) -> Result<Vec<i64>, DecodeError> {
        (0..self.count()?).map(|_| self.i64()).collect()
    }
    pub fn f64s(&mut self) -> Result<Vec<f64>, DecodeError> {
        (0..self.count()?).map(|_| self.f64()).collect()
    }
    pub fn bools(&mut self) -> Result<Vec<bool>, DecodeError> {
        (0..self.count()?)
            .map(|_| match self.u8()? {
                0 => Ok(false),
                1 => Ok(true),
                b => Err(DecodeError(format!("invalid bool byte {b}"))),
            })
            .collect()
    }
}

/// Canonical bytes of a world at a tick: magic, format version, tick, world.
pub fn canonical<W: Encode>(tick: u32, world: &W) -> Vec<u8> {
    encoded(tick, world).into_bytes()
}

/// [`canonical`] in the parts that were written, one after another.
pub(crate) fn canonical_parts<W: Encode>(tick: u32, world: &W) -> Vec<Vec<u8>> {
    encoded(tick, world).into_parts()
}

fn encoded<W: Encode>(tick: u32, world: &W) -> Encoder {
    let mut e = Encoder::default();
    e.buf.extend_from_slice(MAGIC);
    e.u32(FORMAT);
    e.u32(tick);
    world.encode(&mut e);
    e
}

pub fn state_hash(canonical: &[u8]) -> Hash {
    hash_parts(&[canonical])
}

/// The [`state_hash`] of `parts` joined.
pub(crate) fn hash_parts<P: AsRef<[u8]>>(parts: &[P]) -> Hash {
    // the same digest as `blake3::hash`, with the tree hashed on the rayon pool
    let mut hasher = blake3::Hasher::new();
    for part in parts {
        hasher.update_rayon(part.as_ref());
    }
    *hasher.finalize().as_bytes()
}

pub fn hex(hash: &Hash) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Decodes canonical bytes into (tick, world) with `decode` reading the world part.
pub fn decode_canonical_with<W>(
    bytes: &[u8],
    decode: impl FnOnce(&mut Decoder) -> Result<W, DecodeError>,
) -> Result<(u32, W), DecodeError> {
    let mut d = Decoder::new(bytes);
    if &d.take::<4>()? != MAGIC {
        return Err(DecodeError("bad magic".into()));
    }
    let format = d.u32()?;
    if format != FORMAT {
        return Err(DecodeError(format!(
            "snapshot format version {format}, this build reads {FORMAT}"
        )));
    }
    let tick = d.u32()?;
    let world = decode(&mut d)?;
    d.finish()?;
    Ok((tick, world))
}

/// Decodes canonical bytes into (tick, world).
pub fn decode_canonical<W: Decode>(bytes: &[u8]) -> Result<(u32, W), DecodeError> {
    decode_canonical_with(bytes, W::decode)
}

/// In-memory snapshots, content-addressed so identical states share one blob.
#[derive(Default)]
pub struct SnapshotStore {
    by_tick: BTreeMap<u32, Hash>,
    #[expect(
        clippy::disallowed_types,
        reason = "keyed lookup only, never iterated (ADR 0097)"
    )]
    blobs: HashMap<Hash, Vec<u8>>,
    /// The last snapshot of [`SnapshotStore::insert_later`], until the store is changed again.
    pending: Option<Pending>,
}

/// A snapshot's hash and blob.
type Packed = (Hash, Vec<u8>);

/// A snapshot that the pool hashes and compresses while its caller goes on.
struct Pending {
    tick: u32,
    parts: Arc<Vec<Vec<u8>>>,
    packed: Arc<OnceLock<Packed>>,
}

impl Pending {
    fn start(tick: u32, parts: Vec<Vec<u8>>) -> Self {
        let (parts, packed) = (Arc::new(parts), Arc::new(OnceLock::new()));
        let (own, done) = (Arc::clone(&parts), Arc::clone(&packed));
        // the thread that packs may take up the caller's next tick meanwhile, so nobody waits for it: see `read`
        rayon::spawn(move || drop(done.set(pack(&own))));
        Self {
            tick,
            parts,
            packed,
        }
    }

    /// The snapshot's hash and blob, packed here if the pool has not finished.
    fn read(&self) -> Packed {
        let packed = self.packed.get().cloned();
        packed.unwrap_or_else(|| pack(&self.parts))
    }
}

/// The hash of `parts` joined, and their blob: concatenated zstd frames of [`ZSTD_FRAME`] bytes, compressed in parallel and
/// read back whole by `decode_all`.
fn pack<P: AsRef<[u8]> + Sync>(parts: &[P]) -> Packed {
    rayon::join(
        || hash_parts(parts),
        || {
            let frames: Vec<Vec<u8>> = (parts.par_iter())
                .flat_map(|p| p.as_ref().par_chunks(ZSTD_FRAME))
                .map(|c| zstd::bulk::compress(c, ZSTD_LEVEL).expect("zstd compression failed"))
                .collect();
            frames.concat()
        },
    )
}

impl SnapshotStore {
    /// Stores the canonical bytes for `tick` and returns their hash.
    pub fn insert(&mut self, tick: u32, canonical: &[u8]) -> Hash {
        self.settle();
        // compressing ahead of the dedup check costs only on a repeat
        let (hash, blob) = pack(&[canonical]);
        self.put(tick, hash, blob);
        hash
    }

    /// [`SnapshotStore::insert`] of `parts` joined, while the caller goes on. What reads the store before the pool is done packs it again.
    pub(crate) fn insert_later(&mut self, tick: u32, parts: Vec<Vec<u8>>) {
        self.settle();
        self.pending = Some(Pending::start(tick, parts));
    }

    fn put(&mut self, tick: u32, hash: Hash, blob: Vec<u8>) {
        self.blobs.entry(hash).or_insert(blob);
        self.by_tick.insert(tick, hash);
    }

    /// Takes in the pending snapshot.
    fn settle(&mut self) {
        if let Some(pending) = self.pending.take() {
            let (hash, blob) = pending.read();
            self.put(pending.tick, hash, blob);
        }
    }

    /// The latest snapshot at or before `tick`, as (tick, canonical bytes).
    pub fn at_or_before(&self, tick: u32) -> Option<(u32, Vec<u8>)> {
        let unpack = |blob: &[u8]| zstd::stream::decode_all(blob).expect("corrupt snapshot blob");
        let stored = self.by_tick.range(..=tick).next_back();
        if let Some(p) = self.pending.as_ref().filter(|p| p.tick <= tick)
            && stored.is_none_or(|(&t, _)| t <= p.tick)
        {
            return Some((p.tick, unpack(&p.read().1)));
        }
        let (&t, hash) = stored?;
        Some((t, unpack(&self.blobs[hash])))
    }

    /// Drops the snapshots after `tick`, which belong to a timeline left by an intervention.
    pub fn truncate_after(&mut self, tick: u32) {
        self.settle();
        self.by_tick.split_off(&(tick + 1));
        let kept: std::collections::BTreeSet<Hash> = self.by_tick.values().copied().collect();
        self.blobs.retain(|h, _| kept.contains(h));
    }

    pub fn hashes(&self) -> impl Iterator<Item = (u32, Hash)> + '_ {
        let mut all = self.by_tick.clone();
        let pending = self.pending.as_ref();
        all.extend(pending.map(|p| (p.tick, p.read().0)));
        all.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[derive(Debug, PartialEq)]
    struct Sample {
        a: Vec<u32>,
        b: Vec<i64>,
        c: Vec<f64>,
        d: Vec<bool>,
        e: u16,
    }

    impl Encode for Sample {
        fn encode(&self, e: &mut Encoder) {
            e.u32s(&self.a);
            e.i64s(&self.b);
            e.f64s(&self.c);
            e.bools(&self.d);
            e.u16(self.e);
        }
    }

    impl Decode for Sample {
        fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
            Ok(Self {
                a: d.u32s()?,
                b: d.i64s()?,
                c: d.f64s()?,
                d: d.bools()?,
                e: d.u16()?,
            })
        }
    }

    proptest! {
        #[test]
        fn canonical_round_trip(
            a in proptest::collection::vec(any::<u32>(), 0..50),
            b in proptest::collection::vec(any::<i64>(), 0..50),
            c in proptest::collection::vec(-1e300f64..1e300, 0..50),
            d in proptest::collection::vec(any::<bool>(), 0..50),
            e in any::<u16>(),
            tick in any::<u32>(),
        ) {
            let s = Sample { a, b, c, d, e };
            let bytes = canonical(tick, &s);
            let (t, back): (u32, Sample) = decode_canonical(&bytes).unwrap();
            prop_assert_eq!(t, tick);
            prop_assert_eq!(&back, &s);
            prop_assert_eq!(canonical(t, &back), bytes);
        }
    }

    #[test]
    fn truncated_and_trailing_bytes_are_rejected() {
        let s = Sample {
            a: vec![1],
            b: vec![],
            c: vec![],
            d: vec![],
            e: 0,
        };
        let mut bytes = canonical(0, &s);
        assert!(decode_canonical::<Sample>(&bytes[..bytes.len() - 1]).is_err());
        bytes.push(0);
        assert!(decode_canonical::<Sample>(&bytes).is_err());
    }

    /// Items written in parallel, long slices among them, give the bytes of a plain loop.
    #[test]
    fn many_items_are_written_as_one_after_another() {
        let long: Vec<f64> = (0..LONG + 1).map(|x| x as f64).collect();
        let item = |i: usize, e: &mut Encoder| {
            e.u32(i as u32);
            let n = if i.is_multiple_of(EACH) {
                LONG + 1
            } else {
                i % 5
            };
            e.f64s(&long[..n]);
        };
        for n in [0, 3, EACH, 2 * EACH + 7] {
            let (mut plain, mut parallel) = (Encoder::default(), Encoder::default());
            plain.u8(1);
            (0..n).for_each(|i| item(i, &mut plain));
            plain.u8(2);
            parallel.u8(1);
            parallel.each(n, item);
            parallel.u8(2);
            assert!(plain.into_bytes() == parallel.into_bytes(), "{n} items");
        }
    }

    /// Slices long enough to be written in parallel give the bytes, the hash and the snapshot of a plain loop.
    #[test]
    fn long_slices_are_written_as_short_ones() {
        let n = 3 * LONG + 5;
        let s = Sample {
            a: (0..n as u32).collect(),
            b: (0..n as i64).map(|x| x - 7).collect(),
            c: (0..n).map(|x| x as f64 / 3.0).collect(),
            d: vec![true, false],
            e: 9,
        };
        let mut plain = [MAGIC.as_slice(), &FORMAT.to_le_bytes(), &4u32.to_le_bytes()].concat();
        let count = u32::try_from(n).unwrap().to_le_bytes();
        plain.extend(count);
        s.a.iter().for_each(|v| plain.extend(v.to_le_bytes()));
        plain.extend(count);
        s.b.iter().for_each(|v| plain.extend(v.to_le_bytes()));
        plain.extend(count);
        s.c.iter().for_each(|v| plain.extend(v.to_le_bytes()));
        plain.extend([2, 0, 0, 0, 1, 0, 9, 0]);
        assert_eq!(canonical(4, &s), plain);
        let parts = canonical_parts(4, &s);
        assert!(parts.len() > 1);
        assert_eq!(hash_parts(&parts), state_hash(&plain));
        let mut store = SnapshotStore::default();
        store.insert_later(4, parts);
        assert_eq!(store.at_or_before(4), Some((4, plain.clone())));
        let hash = state_hash(&plain);
        assert_eq!(store.hashes().collect::<Vec<_>>(), [(4, hash)]);
        assert_eq!(store.insert(5, &plain), hash);
        assert_eq!(store.hashes().collect::<Vec<_>>(), [(4, hash), (5, hash)]);
        assert_eq!(store.at_or_before(4), Some((4, plain)));
    }

    #[test]
    fn i128_round_trips() {
        let mut e = Encoder::default();
        for v in [0, -1, i128::MIN, i128::MAX, i128::from(i64::MIN) - 1] {
            e.i128(v);
        }
        let bytes = e.into_bytes();
        let mut d = Decoder::new(&bytes);
        for v in [0, -1, i128::MIN, i128::MAX, i128::from(i64::MIN) - 1] {
            assert_eq!(d.i128().unwrap(), v);
        }
        d.finish().unwrap();
    }

    #[test]
    fn old_codec_version_is_a_decode_error() {
        let s = Sample {
            a: vec![1],
            b: vec![2],
            c: vec![],
            d: vec![],
            e: 0,
        };
        let mut bytes = canonical(7, &s);
        for old in [0, FORMAT - 1, FORMAT + 1] {
            bytes[4..8].copy_from_slice(&old.to_le_bytes());
            let err = decode_canonical::<Sample>(&bytes).unwrap_err();
            assert!(
                err.0.contains(&format!("version {old}")),
                "{err} does not name version {old}"
            );
        }
    }

    #[test]
    fn identical_states_share_a_blob() {
        let mut store = SnapshotStore::default();
        let h1 = store.insert(12, b"same");
        let h2 = store.insert(24, b"same");
        assert_eq!(h1, h2);
        assert_eq!(store.blobs.len(), 1);
        assert_eq!(store.at_or_before(30).unwrap(), (24, b"same".to_vec()));
        assert_eq!(store.at_or_before(23).unwrap().0, 12);
    }
}
