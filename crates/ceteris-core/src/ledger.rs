//! Double-entry ledger for money (fixed-point minor units) and goods (`f64`), Section 4.6.
//! Money only moves between accounts; goods appear and disappear only through
//! `create` and `destroy`, which are tallied and checked every tick. An account is narrow
//! (balance within `i64`) or wide (`i128`, for accounts that aggregate many others; ADR 0106),
//! chosen when it is opened.

use rayon::prelude::*;

use crate::invariant::{Violation, overflow};
use crate::snapshot::{Decode, DecodeError, Decoder, Encode, Encoder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(pub u32);

/// Tag on a money transfer, for sector flow matrices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flow(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub flow: Flow,
    pub from: AccountId,
    pub to: AccountId,
    pub amount: i64,
}

pub const GOODS_TOLERANCE: f64 = 1e-9;

/// One good's holdings of every account and its tallies, taken out of a [`Ledger`] by
/// [`Ledger::take_columns`]: the ledger's goods operations on that good, with the same
/// arithmetic in the same order.
#[derive(Clone, Debug, Default)]
pub struct GoodColumn {
    good: usize,
    goods: Vec<f64>,
    created: f64,
    destroyed: f64,
}

impl GoodColumn {
    pub fn good(&self) -> usize {
        self.good
    }

    pub fn goods(&self, a: AccountId) -> f64 {
        self.goods[a.0 as usize]
    }

    pub fn ship(&mut self, from: AccountId, to: AccountId, qty: f64) {
        self.goods[from.0 as usize] -= qty;
        self.goods[to.0 as usize] += qty;
    }

    pub fn create(&mut self, a: AccountId, qty: f64) {
        self.goods[a.0 as usize] += qty;
        self.created += qty;
    }

    pub fn destroy(&mut self, a: AccountId, qty: f64) {
        self.goods[a.0 as usize] -= qty;
        self.destroyed += qty;
    }
}

/// One run of accounts of a [`ProvinceLedger`].
struct Part<'a> {
    base: usize,
    money: &'a mut [i128],
    wide: &'a [bool],
    goods: &'a mut [f64],
    tally: &'a mut [i128],
}

/// A province's accounts of the ledger, taken by [`Ledger::province_slices`] so that provinces
/// run in parallel. The operations are the ledger's, with the same arithmetic; naming an
/// account outside the province's runs panics.
pub struct ProvinceLedger<'a> {
    n_goods: usize,
    tracked: u64,
    parts: [Part<'a>; 3],
    journal: Vec<Entry>,
    outside: Vec<Outside>,
    created: Vec<f64>,
    destroyed: Vec<f64>,
}

/// What a province's task paid an account of none of its runs, on balance, and what of that in tracked flows.
struct Outside {
    account: AccountId,
    paid: i128,
    tallied: i128,
}

/// What a province's task leaves for [`Ledger::put_province_slices`].
pub struct ProvinceTotals {
    journal: Vec<Entry>,
    outside: Vec<Outside>,
    created: Vec<f64>,
    destroyed: Vec<f64>,
}

impl<'a> ProvinceLedger<'a> {
    fn find(&self, a: AccountId) -> Option<(usize, usize)> {
        let i = a.0 as usize;
        self.parts
            .iter()
            .position(|p| i >= p.base && i - p.base < p.money.len())
            .map(|r| (r, i - self.parts[r].base))
    }

    fn locate(&self, a: AccountId) -> (usize, usize) {
        self.find(a)
            .unwrap_or_else(|| panic!("account {a:?} is outside the province"))
    }

    /// The money of `a`, an account of the province.
    pub fn money_wide(&self, a: AccountId) -> i128 {
        let (r, o) = self.locate(a);
        self.parts[r].money[o]
    }

    pub fn goods(&self, a: AccountId, good: usize) -> f64 {
        let (r, o) = self.locate(a);
        self.parts[r].goods[o * self.n_goods + good]
    }

    fn slot(&mut self, a: AccountId, good: usize) -> &mut f64 {
        let (r, o) = self.locate(a);
        &mut self.parts[r].goods[o * self.n_goods + good]
    }

    pub fn ship(&mut self, from: AccountId, to: AccountId, good: usize, qty: f64) {
        *self.slot(from, good) -= qty;
        *self.slot(to, good) += qty;
    }

    pub fn create(&mut self, a: AccountId, good: usize, qty: f64) {
        *self.slot(a, good) += qty;
        self.created[good] += qty;
    }

    pub fn destroy(&mut self, a: AccountId, good: usize, qty: f64) {
        *self.slot(a, good) -= qty;
        self.destroyed[good] += qty;
    }

    /// [`ProvinceLedger::destroy`] without its tally, for the caller to add in the order it must run
    /// ([`Ledger::tally_destroyed`]).
    pub fn use_up(&mut self, a: AccountId, good: usize, qty: f64) {
        *self.slot(a, good) -= qty;
    }

    pub fn transfer(&mut self, flow: Flow, from: AccountId, to: AccountId, amount: i64) {
        let (fr, fo) = self.locate(from);
        let (tr, to_o) = self.locate(to);
        let amount_wide = i128::from(amount);
        let p = &mut self.parts[fr];
        p.money[fo] = moved(p.money[fo], p.wide[fo], -amount_wide);
        let p = &mut self.parts[tr];
        p.money[to_o] = moved(p.money[to_o], p.wide[to_o], amount_wide);
        self.journal.push(Entry {
            flow,
            from,
            to,
            amount,
        });
        if tracks(self.tracked, flow) {
            if let Some(to) = self.parts[tr].tally.get_mut(to_o) {
                *to = credit(*to, amount);
            }
            if let Some(from) = self.parts[fr].tally.get_mut(fo) {
                *from = debit(*from, amount);
            }
        }
    }

    /// [`ProvinceLedger::transfer`] of a payment, nothing for 0, that also takes accounts outside the province. Those
    /// move by the integer sum of the task's payments in [`Ledger::put_province_slices`], so an overflow is caught
    /// at that sum, as in [`Ledger::post`]. For a few such accounts a task: each payment searches them.
    pub fn settle(&mut self, flow: Flow, from: AccountId, to: AccountId, amount: i64) {
        if amount == 0 {
            return;
        }
        let tracked = tracks(self.tracked, flow);
        for (a, x) in [(from, -i128::from(amount)), (to, i128::from(amount))] {
            let Some((r, o)) = self.find(a) else {
                let at = (self.outside.iter().rposition(|s| s.account == a)).unwrap_or_else(|| {
                    self.outside.push(Outside {
                        account: a,
                        paid: 0,
                        tallied: 0,
                    });
                    self.outside.len() - 1
                });
                self.outside[at].paid += x;
                self.outside[at].tallied += if tracked { x } else { 0 };
                continue;
            };
            let p = &mut self.parts[r];
            p.money[o] = moved(p.money[o], p.wide[o], x);
            if tracked && let Some(tally) = p.tally.get_mut(o) {
                *tally = add_tally(*tally, x);
            }
        }
        self.journal.push(Entry {
            flow,
            from,
            to,
            amount,
        });
    }

    /// Ends the slices' borrow of the ledger, keeping the journal block and the partials.
    pub fn finish(self) -> ProvinceTotals {
        ProvinceTotals {
            journal: self.journal,
            outside: self.outside,
            created: self.created,
            destroyed: self.destroyed,
        }
    }
}

/// [`Ledger::transfer`]s of many accounts into `N` accounts: the same balances, tallies and
/// journal. A receiver's balance moves by the integer sum of what it was paid, so an overflow
/// is caught at that sum, as in [`Ledger::post`].
pub struct Collection<'a, const N: usize> {
    ledger: &'a mut Ledger,
    to: [AccountId; N],
    received: [i128; N],
    /// What of `received` was paid in tracked flows.
    tallied: [i128; N],
}

impl<const N: usize> Collection<'_, N> {
    /// The money of `a`, which is none of the receivers.
    #[inline]
    pub fn money(&self, a: AccountId) -> i64 {
        debug_assert!(!self.to.contains(&a));
        self.ledger.money(a)
    }

    /// Pays `amount` from `from`, which is none of the receivers, to receiver `k`; nothing for 0.
    #[inline]
    pub fn pay(&mut self, flow: Flow, from: AccountId, k: usize, amount: i64) {
        if amount == 0 {
            return;
        }
        let (l, to, f) = (&mut *self.ledger, self.to[k], from.0 as usize);
        debug_assert!(l.is_open(from) && l.is_open(to) && !self.to.contains(&from));
        l.money[f] = l.moved(f, -i128::from(amount));
        l.journal.tail().push(Entry {
            flow,
            from,
            to,
            amount,
        });
        self.received[k] += i128::from(amount);
        if tracks(l.tracked, flow) {
            self.tallied[k] += i128::from(amount);
            if let Some(from) = l.tally.get_mut(f) {
                *from = debit(*from, amount);
            }
        }
    }

    /// The ledger, with every payment so far received.
    pub fn ledger(&mut self) -> &mut Ledger {
        self.receive();
        self.ledger
    }

    fn receive(&mut self) {
        let l = &mut *self.ledger;
        for (k, to) in self.to.iter().enumerate() {
            let t = to.0 as usize;
            l.money[t] = l.moved(t, std::mem::take(&mut self.received[k]));
            let paid = std::mem::take(&mut self.tallied[k]);
            if let Some(tally) = l.tally.get_mut(t) {
                *tally = add_tally(*tally, paid);
            }
        }
    }
}

impl<const N: usize> Drop for Collection<'_, N> {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.receive();
        }
    }
}

/// A quantity that a holder uses up of a good: (holder, good, quantity).
pub type Draw = (usize, usize, f64);

/// Entries per parallel chunk of [`Ledger::post`].
const POST_CHUNK: usize = 1 << 17;

/// Lanes of [`Ledger::post`]: chunk `i` sums into lane `i % POST_LANES`, a lane taking its
/// chunks in order. Fixed, not per thread, so an overflow is caught at the same lane addition
/// at any thread count.
const POST_LANES: usize = 32;

/// Accounts per parallel task when [`Ledger::post`] applies its sums.
const ACCOUNT_CHUNK: usize = 1 << 12;

/// Accounts per mark of a lane that it moved the money of one of them. Most lanes of a tick hold the payments of few accounts,
/// so only marked runs are added up and cleared. Divides [`ACCOUNT_CHUNK`].
const MARK: usize = 1 << 8;

/// Whether `flow` is in the tracked set `mask` ([`Ledger::track`]).
fn tracks(mask: u64, flow: Flow) -> bool {
    flow.0 < 64 && mask >> flow.0 & 1 == 1
}

/// A tally plus a tracked amount. Tallies are `i128` on every account, narrow or wide (#1446),
/// so leaving the range takes more than 2^64 entries on one account in one tick; the check
/// keeps that loud rather than wrapping (#911).
fn credit(tally: i128, amount: i64) -> i128 {
    add_tally(tally, i128::from(amount))
}

/// A tally plus a sum of tracked amounts, checked as [`credit`] is.
fn add_tally(tally: i128, sum: i128) -> i128 {
    (tally.checked_add(sum)).unwrap_or_else(|| overflow("tally overflow".into()))
}

/// Adds a tracked payment of `amount` from account `f` to account `t` to the tallies kept.
#[inline]
fn tally_payment(tally: &mut [i128], f: usize, t: usize, amount: i64) {
    if let Some(to) = tally.get_mut(t) {
        *to = credit(*to, amount);
    }
    if let Some(from) = tally.get_mut(f) {
        *from = debit(*from, amount);
    }
}

/// A tally less a tracked amount, checked as [`credit`] is.
fn debit(tally: i128, amount: i64) -> i128 {
    tally
        .checked_sub(i128::from(amount))
        .unwrap_or_else(|| overflow("tally overflow".into()))
}

/// `balance + delta` for an account of the given kind, an [`overflow`] past its range.
#[inline]
fn moved(balance: i128, wide: bool, delta: i128) -> i128 {
    match balance.checked_add(delta) {
        Some(next) if wide || i64::try_from(next).is_ok() => next,
        _ => overflow("ledger overflow".into()),
    }
}

/// Working space of [`Ledger::post`], kept by the caller between calls: one sum per account
/// for each lane, zero between calls. `dirty` marks a call that did not finish (an overflow
/// panic), whose sums the next call clears first.
#[derive(Clone, Debug, Default)]
pub struct PostScratch {
    deltas: Vec<Vec<i128>>,
    /// Per lane, whether a sum of each run of [`MARK`] accounts moved.
    marks: Vec<Vec<bool>>,
    dirty: bool,
    /// Per lane, its entries of tallied flows.
    tallied: Vec<Vec<Entry>>,
}

/// The entries of a tick as the blocks they were posted in, in posting order. Posted blocks
/// are kept, not copied; `pool` holds emptied buffers for the next tick.
#[derive(Clone, Debug, Default)]
struct Journal {
    blocks: Vec<Vec<Entry>>,
    pool: Vec<Vec<Entry>>,
    /// How many buffers the tick has asked `pool` for.
    asked: usize,
    /// Whether the last block takes single transfers.
    open_tail: bool,
}

impl Journal {
    fn buffer(&mut self) -> Vec<Entry> {
        self.asked += 1;
        self.pool.pop().unwrap_or_default()
    }

    /// The block that takes single transfers.
    fn tail(&mut self) -> &mut Vec<Entry> {
        if !self.open_tail {
            let b = self.buffer();
            self.blocks.push(b);
            self.open_tail = true;
        }
        self.blocks.last_mut().expect("tail block")
    }

    fn seal(&mut self, block: Vec<Entry>) {
        self.blocks.push(block);
        self.open_tail = false;
    }

    fn clear(&mut self) {
        // the n-th buffer goes back to the tick's n-th asking, whose block is as large most months;
        // blocks made elsewhere come in every tick, and none of those goes out again
        let kept = self.asked;
        self.pool.clear();
        self.pool
            .extend(self.blocks.drain(..).take(kept).map(|mut b| {
                let used = b.len();
                b.clear();
                // else every buffer grows to the largest block it ever held
                if b.capacity() > 4 * used {
                    b.shrink_to(2 * used);
                }
                b
            }));
        self.pool.reverse();
        self.asked = 0;
        self.open_tail = false;
    }

    fn iter(&self) -> impl Iterator<Item = &Entry> + Clone {
        self.blocks.iter().flatten()
    }

    fn len(&self) -> usize {
        self.blocks.iter().map(Vec::len).sum()
    }
}

impl PartialEq for Journal {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

/// A tick's journal, read in posting order ([`Ledger::journal`]).
#[derive(Clone, Copy)]
pub struct JournalView<'a>(&'a Journal);

impl<'a> JournalView<'a> {
    pub fn iter(&self) -> impl Iterator<Item = &'a Entry> + Clone {
        self.0.iter()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The entries in runs of at most `size`, in order.
    pub fn parts(&self, size: usize) -> impl Iterator<Item = &'a [Entry]> {
        self.0.blocks.iter().flat_map(move |b| b.chunks(size))
    }

    /// The entries from position `start` on.
    pub fn since(&self, start: usize) -> impl Iterator<Item = &'a Entry> + Clone {
        self.0.iter().skip(start)
    }
}

impl<'a> IntoIterator for JournalView<'a> {
    type Item = &'a Entry;
    type IntoIter = std::iter::Flatten<std::slice::Iter<'a, Vec<Entry>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.blocks.iter().flatten()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    n_goods: usize,
    /// Balances of every account; a narrow account's stays within `i64`.
    money: Vec<i128>,
    wide: Vec<bool>,
    goods: Vec<f64>,
    open: Vec<bool>,
    journal: Journal,
    /// Flows whose net amount per account this tick is kept in `tally` ([`Ledger::track`]).
    tracked: u64,
    /// `i128` on every account, as balances are held: a pool's gross flows in a tick can pass
    /// `i64` while its balance and every pop's tally stay small (#1446).
    tally: Vec<i128>,
    /// How many accounts, the first ones opened, have a tally.
    tallied: usize,
    created: Vec<f64>,
    destroyed: Vec<f64>,
    opening: Vec<f64>,
}

impl Ledger {
    pub fn new(n_goods: usize) -> Self {
        Self {
            n_goods,
            money: Vec::new(),
            wide: Vec::new(),
            goods: Vec::new(),
            open: Vec::new(),
            journal: Journal::default(),
            tracked: 0,
            tally: Vec::new(),
            tallied: usize::MAX,
            created: vec![0.0; n_goods],
            destroyed: vec![0.0; n_goods],
            opening: vec![0.0; n_goods],
        }
    }

    /// Opens a narrow account, whose balance stays within `i64`.
    pub fn open(&mut self) -> AccountId {
        self.open_as(false)
    }

    /// Opens a wide account, whose balance is an `i128`.
    pub fn open_wide(&mut self) -> AccountId {
        self.open_as(true)
    }

    fn open_as(&mut self, wide: bool) -> AccountId {
        let id = AccountId(u32::try_from(self.money.len()).expect("account space exhausted"));
        self.money.push(0);
        if self.tally.len() < self.tallied {
            self.tally.push(0);
        }
        self.wide.push(wide);
        self.goods.extend(std::iter::repeat_n(0.0, self.n_goods));
        self.open.push(true);
        id
    }

    /// Closes an empty account. Its ID is never reused.
    pub fn close(&mut self, a: AccountId) {
        assert!(self.is_open(a), "closing closed account {a:?}");
        assert_eq!(self.money_wide(a), 0, "closing account {a:?} with money");
        assert!(
            self.holdings(a).iter().all(|&q| q == 0.0),
            "closing account {a:?} with goods"
        );
        self.open[a.0 as usize] = false;
    }

    /// Accounts ever opened, closed ones included.
    pub fn n_accounts(&self) -> usize {
        self.money.len()
    }

    pub fn is_open(&self, a: AccountId) -> bool {
        self.open[a.0 as usize]
    }

    pub fn is_wide(&self, a: AccountId) -> bool {
        self.wide[a.0 as usize]
    }

    /// The balance of `a`; panics where it does not fit an `i64` (only a wide account's can
    /// leave that range: read it with [`Ledger::money_wide`]).
    pub fn money(&self, a: AccountId) -> i64 {
        i64::try_from(self.money[a.0 as usize])
            .unwrap_or_else(|_| panic!("account {a:?} holds beyond i64; read it wide"))
    }

    pub fn money_wide(&self, a: AccountId) -> i128 {
        self.money[a.0 as usize]
    }

    /// `balance + delta` for account index `i`, panicking past its kind's range.
    #[inline]
    fn moved(&self, i: usize, delta: i128) -> i128 {
        moved(self.money[i], self.wide[i], delta)
    }

    pub fn goods(&self, a: AccountId, good: usize) -> f64 {
        self.holdings(a)[good]
    }

    fn holdings(&self, a: AccountId) -> &[f64] {
        let start = a.0 as usize * self.n_goods;
        &self.goods[start..start + self.n_goods]
    }

    fn slot(&mut self, a: AccountId, good: usize) -> &mut f64 {
        debug_assert!(self.is_open(a), "goods on closed account {a:?}");
        &mut self.goods[a.0 as usize * self.n_goods + good]
    }

    /// Payments of many accounts into the accounts `to`, whose own balances move when the
    /// [`Collection`] is dropped or gives the ledger back.
    pub fn collect<const N: usize>(&mut self, to: [AccountId; N]) -> Collection<'_, N> {
        Collection {
            ledger: self,
            to,
            received: [0; N],
            tallied: [0; N],
        }
    }

    /// Makes room in the journal for `n` more single transfers.
    pub fn reserve(&mut self, n: usize) {
        self.journal.tail().reserve(n);
    }

    #[inline]
    pub fn transfer(&mut self, flow: Flow, from: AccountId, to: AccountId, amount: i64) {
        debug_assert!(self.is_open(from) && self.is_open(to));
        let (f, t) = (from.0 as usize, to.0 as usize);
        let amount_wide = i128::from(amount);
        self.money[f] = self.moved(f, -amount_wide);
        self.money[t] = self.moved(t, amount_wide);
        self.journal.tail().push(Entry {
            flow,
            from,
            to,
            amount,
        });
        if tracks(self.tracked, flow) {
            tally_payment(&mut self.tally, f, t, amount);
        }
    }

    /// Keeps, from the next [`Ledger::begin_tick`] on, the net amount this tick over the entries
    /// of `flows` of each of the first `accounts` accounts opened: the sum the journal gives,
    /// without reading it ([`Ledger::tally`]).
    /// Flow ids below 64 only.
    pub fn track(&mut self, flows: &[Flow], accounts: usize) {
        self.tallied = accounts;
        self.tally.resize(accounts.min(self.money.len()), 0);
        self.tracked = flows.iter().fold(0, |mask, f| {
            assert!(f.0 < 64, "tracked flow {} is 64 or more", f.0);
            mask | 1 << f.0
        });
    }

    /// Account `a`'s credits less debits this tick in the tracked flows, exact for an account
    /// of either kind. Panics on an account that has no tally ([`Ledger::track`]).
    pub fn tally(&self, a: AccountId) -> i128 {
        self.tally[a.0 as usize]
    }

    /// [`Ledger::transfer`] of each entry in turn: the same balances and journal. Each
    /// account's money moves by the integer sum of its entries, summed in `i128` over chunks
    /// in parallel and added in chunk order, so an overflow is caught at a chunk's addition to
    /// the balance rather than at the step that would cross the bound. `scratch` keeps the
    /// chunks' sums between calls.
    pub fn post(&mut self, entries: &[Entry], scratch: &mut PostScratch) {
        self.post_all(&[entries], scratch);
    }

    /// [`Ledger::post`] of the blocks in turn, in one pass: the same balances and journal,
    /// with each block cut into chunks of its own.
    pub fn post_all(&mut self, blocks: &[&[Entry]], scratch: &mut PostScratch) {
        self.apply(blocks, scratch);
        for block in blocks {
            let mut kept = self.journal.buffer();
            // an indexed parallel extend writes in place, in order
            kept.par_extend(block.par_iter().copied());
            self.journal.seal(kept);
        }
    }

    /// [`Ledger::post_all`] without copying the journal: each block is swapped for an empty
    /// buffer of the ledger's pool and kept as it is until [`Ledger::begin_tick`] empties it
    /// into the pool again.
    pub fn post_blocks(&mut self, blocks: &mut [&mut Vec<Entry>], scratch: &mut PostScratch) {
        let refs: Vec<&[Entry]> = blocks.iter().map(|b| &b[..]).collect();
        self.apply(&refs, scratch);
        for block in blocks {
            let kept = std::mem::replace(&mut **block, self.journal.buffer());
            self.journal.seal(kept);
        }
    }

    /// [`Ledger::transfer`] of each entry in turn, for entries worked out elsewhere: `block` becomes the journal's.
    pub fn post_block(&mut self, block: Vec<Entry>) {
        for e in &block {
            debug_assert!(self.is_open(e.from) && self.is_open(e.to));
            let (f, t) = (e.from.0 as usize, e.to.0 as usize);
            let amount = i128::from(e.amount);
            self.money[f] = self.moved(f, -amount);
            self.money[t] = self.moved(t, amount);
            if tracks(self.tracked, e.flow) {
                tally_payment(&mut self.tally, f, t, e.amount);
            }
        }
        self.journal.seal(block);
    }

    /// Moves the money of `blocks`: each account by the integer sum of its entries, summed in
    /// `i128` over `POST_LANES` lanes in parallel and added in lane order.
    fn apply(&mut self, blocks: &[&[Entry]], scratch: &mut PostScratch) {
        let all: Vec<&[Entry]> = blocks.iter().flat_map(|b| b.chunks(POST_CHUNK)).collect();
        let n = self.money.len();
        let lanes = POST_LANES.min(all.len());
        if scratch.dirty {
            scratch.deltas.iter_mut().for_each(|d| d.fill(0));
            scratch.marks.iter_mut().for_each(|m| m.fill(false));
        }
        if scratch.deltas.len() < lanes {
            scratch.deltas.resize_with(lanes, Vec::new);
            scratch.marks.resize_with(lanes, Vec::new);
        }
        if scratch.tallied.len() < lanes {
            scratch.tallied.resize_with(lanes, Vec::new);
        }
        let deltas = &mut scratch.deltas[..lanes];
        // every delta is zero between calls, so this only sizes them
        deltas.iter_mut().for_each(|d| d.resize(n, 0));
        let marks = &mut scratch.marks[..lanes];
        (marks.iter_mut()).for_each(|m| m.resize(n.div_ceil(MARK), false));
        let (open, tracked) = (&self.open, self.tracked);
        scratch.dirty = true;
        let all = &all;
        deltas
            .par_iter_mut()
            .zip(marks.par_iter_mut())
            .zip(scratch.tallied[..lanes].par_iter_mut())
            .enumerate()
            .for_each(|(lane, ((delta, marks), tallied))| {
                tallied.clear();
                for chunk in all.iter().skip(lane).step_by(POST_LANES) {
                    for e in *chunk {
                        debug_assert!(open[e.from.0 as usize] && open[e.to.0 as usize]);
                        let (f, t) = (e.from.0 as usize, e.to.0 as usize);
                        delta[f] -= i128::from(e.amount);
                        delta[t] += i128::from(e.amount);
                        marks[f / MARK] = true;
                        marks[t / MARK] = true;
                        if tracks(tracked, e.flow) {
                            tallied.push(*e);
                        }
                    }
                }
            });
        for e in scratch.tallied[..lanes].iter().flatten() {
            let (t, f) = (e.to.0 as usize, e.from.0 as usize);
            tally_payment(&mut self.tally, f, t, e.amount);
        }
        // each account adds its lane sums in lane order; accounts are independent, so they
        // run in parallel
        let (lanes_of, wide) = (|| deltas.iter().zip(&*marks), &self.wide);
        self.money
            .par_chunks_mut(ACCOUNT_CHUNK)
            .zip(wide.par_chunks(ACCOUNT_CHUNK))
            .enumerate()
            .for_each(|(k, (money, wide))| {
                let runs = money.chunks_mut(MARK).zip(wide.chunks(MARK));
                for (r, (money, wide)) in runs.enumerate() {
                    let run = k * (ACCOUNT_CHUNK / MARK) + r;
                    for (delta, _) in lanes_of().filter(|(_, marks)| marks[run]) {
                        let delta = &delta[run * MARK..];
                        for ((m, &wide), &d) in money.iter_mut().zip(wide).zip(delta) {
                            if d != 0 {
                                *m = moved(*m, wide, d);
                            }
                        }
                    }
                }
            });
        (deltas.par_iter_mut().zip(marks)).for_each(|(delta, marks)| {
            for (run, marked) in delta.chunks_mut(MARK).zip(marks) {
                if std::mem::take(marked) {
                    run.fill(0);
                }
            }
        });
        scratch.dirty = false;
    }

    pub fn ship(&mut self, from: AccountId, to: AccountId, good: usize, qty: f64) {
        *self.slot(from, good) -= qty;
        *self.slot(to, good) += qty;
    }

    pub fn create(&mut self, a: AccountId, good: usize, qty: f64) {
        *self.slot(a, good) += qty;
        self.created[good] += qty;
    }

    pub fn destroy(&mut self, a: AccountId, good: usize, qty: f64) {
        *self.slot(a, good) -= qty;
        self.destroyed[good] += qty;
    }

    /// [`Ledger::destroy`] of every [`Draw`] of `blocks` in turn, `account` giving each holder's account. The
    /// blocks run in parallel, so each must hold a run of accounts of its own, after the runs of those before it.
    pub fn destroy_blocks(
        &mut self,
        blocks: &[Vec<Draw>],
        account: impl Fn(usize) -> AccountId + Sync,
    ) {
        let ng = self.n_goods;
        let at = |holder: usize| account(holder).0 as usize * ng;
        let (mut rest, mut from) = (&mut self.goods[..], 0);
        let mut runs = Vec::with_capacity(blocks.len());
        for block in blocks {
            let (Some(first), Some(last)) = (block.first(), block.last()) else {
                continue;
            };
            let (lo, hi) = (at(first.0), at(last.0) + ng);
            let (run, tail) = rest[lo - from..].split_at_mut(hi - lo);
            runs.push((block, lo, run));
            (rest, from) = (tail, hi);
        }
        runs.into_par_iter().for_each(|(block, lo, run)| {
            for &(holder, good, qty) in block {
                run[at(holder) + good - lo] -= qty;
            }
        });
        // each good's in the order of the blocks
        (self.destroyed.par_iter_mut().enumerate()).for_each(|(g, total)| {
            for &(_, _, qty) in blocks.iter().flatten().filter(|x| x.1 == g) {
                *total += qty;
            }
        });
    }

    /// Splits the ledger into one [`ProvinceLedger`] per entry of `ranges`, each holding three
    /// runs of accounts (RFC 0317 D3): mutable money, goods and tally slices, and a journal
    /// block of its own. The runs of all provinces must be disjoint; they may come in any
    /// order. The slices end with [`Ledger::put_province_slices`].
    pub fn province_slices(
        &mut self,
        ranges: &[[std::ops::Range<usize>; 3]],
    ) -> Vec<ProvinceLedger<'_>> {
        let ng = self.n_goods;
        // each kind of run mostly ascends over the provinces, so the sort has little to do
        let mut order: Vec<(usize, usize)> = (0..3)
            .flat_map(|r| (0..ranges.len()).map(move |p| (p, r)))
            .filter(|&(p, r)| !ranges[p][r].is_empty())
            .collect();
        order.sort_by_key(|&(p, r)| ranges[p][r].start);
        let mut parts: Vec<[Option<Part<'_>>; 3]> =
            (0..ranges.len()).map(|_| [None, None, None]).collect();
        let (mut money, mut goods, mut tally) = (
            &mut self.money[..],
            &mut self.goods[..],
            &mut self.tally[..],
        );
        let mut at = 0;
        for (p, r) in order {
            let run = &ranges[p][r];
            assert!(run.start >= at, "overlapping province account runs");
            let (skip, len) = (run.start - at, run.len());
            let (_, rest) = std::mem::take(&mut money).split_at_mut(skip);
            let (m, rest) = rest.split_at_mut(len);
            money = rest;
            // the accounts past the last tally have none
            let (_, rest) = std::mem::take(&mut tally)
                .split_at_mut_checked(skip)
                .unwrap_or_default();
            let kept = len.min(rest.len());
            let (t, rest) = rest.split_at_mut(kept);
            tally = rest;
            let (_, rest) = std::mem::take(&mut goods).split_at_mut(skip * ng);
            let (g, rest) = rest.split_at_mut(len * ng);
            goods = rest;
            at = run.end;
            parts[p][r] = Some(Part {
                base: run.start,
                money: m,
                wide: &self.wide[run.clone()],
                goods: g,
                tally: t,
            });
        }
        let tracked = self.tracked;
        let journals: Vec<Vec<Entry>> = parts.iter().map(|_| self.journal.buffer()).collect();
        (parts.into_par_iter().zip(journals).with_min_len(64))
            .map(|([a, b, c], journal)| ProvinceLedger {
                n_goods: ng,
                tracked,
                parts: [a, b, c].map(|x| {
                    x.unwrap_or(Part {
                        base: 0,
                        money: &mut [],
                        wide: &[],
                        goods: &mut [],
                        tally: &mut [],
                    })
                }),
                journal,
                outside: Vec::new(),
                created: vec![0.0; ng],
                destroyed: vec![0.0; ng],
            })
            .collect()
    }

    /// Ends [`Ledger::province_slices`]: appends the provinces' journal blocks in the order
    /// given, the serial journal entry for entry, and adds their created and destroyed
    /// partials in that order (RFC 0317 D3 B).
    pub fn put_province_slices(&mut self, done: Vec<ProvinceTotals>) {
        for d in done {
            for x in &d.outside {
                let i = x.account.0 as usize;
                debug_assert!(self.is_open(x.account));
                self.money[i] = self.moved(i, x.paid);
                if let Some(tally) = self.tally.get_mut(i) {
                    *tally = add_tally(*tally, x.tallied);
                }
            }
            if d.journal.is_empty() {
                self.journal.pool.push(d.journal);
            } else {
                self.journal.seal(d.journal);
            }
            for (t, p) in self.created.iter_mut().zip(&d.created) {
                *t += p;
            }
            for (t, p) in self.destroyed.iter_mut().zip(&d.destroyed) {
                *t += p;
            }
        }
    }

    /// Copies goods `goods` out into `cols`, one column per good, so that each good's moves can
    /// run on their own ([`GoodColumn`]); `cols` keeps its buffers between calls. Until
    /// [`Ledger::put_columns`] the ledger holds stale quantities of those goods.
    pub fn take_columns(&self, goods: std::ops::Range<usize>, cols: &mut Vec<GoodColumn>) {
        assert!(
            goods.end <= self.n_goods,
            "goods {goods:?} of {}",
            self.n_goods
        );
        cols.resize_with(goods.len(), GoodColumn::default);
        cols.par_iter_mut().enumerate().for_each(|(i, c)| {
            let g = goods.start + i;
            c.good = g;
            c.created = self.created[g];
            c.destroyed = self.destroyed[g];
            c.goods.clear();
            c.goods
                .extend(self.goods.chunks_exact(self.n_goods).map(|h| h[g]));
        });
    }

    /// Writes back the columns of [`Ledger::take_columns`].
    pub fn put_columns(&mut self, cols: &[GoodColumn]) {
        for c in cols {
            self.created[c.good] = c.created;
            self.destroyed[c.good] = c.destroyed;
        }
        let ng = self.n_goods;
        self.goods
            .par_chunks_mut(ACCOUNT_CHUNK * ng)
            .enumerate()
            .for_each(|(k, chunk)| {
                let lo = k * ACCOUNT_CHUNK;
                for (j, h) in chunk.chunks_exact_mut(ng).enumerate() {
                    for c in cols {
                        h[c.good] = c.goods[lo + j];
                    }
                }
            });
    }

    /// Counts `used`, taken off its holders by [`ProvinceLedger::use_up`], as destroyed, one quantity after another.
    pub fn tally_destroyed(&mut self, good: usize, used: impl Iterator<Item = f64>) {
        used.for_each(|q| self.destroyed[good] += q);
    }

    /// Quantity of `good` destroyed this tick (the tally the goods identity checks).
    pub fn destroyed(&self, good: usize) -> f64 {
        self.destroyed[good]
    }

    /// Quantity of `good` in all accounts together, summed in their order.
    pub fn total(&self, good: usize) -> f64 {
        self.goods.iter().skip(good).step_by(self.n_goods).sum()
    }

    pub fn journal(&self) -> JournalView<'_> {
        JournalView(&self.journal)
    }

    /// Every good's total over the accounts, each column summed by `fixed_sum`.
    fn good_totals(&self) -> Vec<f64> {
        crate::reduce::fixed_sum_columns(&self.goods, self.n_goods, self.n_accounts())
    }

    /// [`Ledger::begin_tick`], with the entries of flow `carried` that the journal holds from
    /// position `from` on kept in the new tick's journal, in order, and in its tallies where
    /// the flow is tracked, their money not moved again: postings made between ticks, at an
    /// edit's tick boundary, belong to the tick that follows (ADR 0909). `from` is the
    /// journal's length ([`JournalView::len`]) before the first of them, so entries of the
    /// tick just ended, a carried flow's included, are not carried twice.
    pub fn begin_tick_carrying(&mut self, carried: Flow, from: usize) {
        let kept: Vec<Entry> = self
            .journal
            .iter()
            .skip(from)
            .filter(|e| e.flow == carried)
            .copied()
            .collect();
        self.begin_tick();
        let tracked = tracks(self.tracked, carried);
        for e in kept {
            if tracked {
                let (t, f) = (e.to.0 as usize, e.from.0 as usize);
                tally_payment(&mut self.tally, f, t, e.amount);
            }
            self.journal.tail().push(e);
        }
    }

    /// Puts back into the journal an entry whose money the balances already hold: a posting made
    /// between ticks that a snapshot carried ([`Ledger::begin_tick_carrying`]).
    pub fn restore_entry(&mut self, entry: Entry) {
        self.journal.tail().push(entry);
    }

    pub fn begin_tick(&mut self) {
        self.journal.clear();
        self.tally.fill(0);
        self.created.fill(0.0);
        self.destroyed.fill(0.0);
        let _span = crate::timing::span("begin.totals", crate::timing::NONE);
        self.opening = self.good_totals();
    }

    pub fn check(&self, tick: u32) -> Result<(), Violation> {
        let net = self
            .money
            .iter()
            .try_fold(0i128, |acc, &m| acc.checked_add(m));
        let Some(net) = net else {
            return Err(Violation::new(
                tick,
                "money",
                "balances overflow i128".into(),
            ));
        };
        if net != 0 {
            return Err(Violation::new(
                tick,
                "money",
                format!("balances sum to {net}"),
            ));
        }
        let span = crate::timing::span("end.ledger.sign", crate::timing::NONE);
        let bad = self
            .goods
            .par_iter()
            .position_first(|&q| q.is_nan() || q < 0.0);
        drop(span);
        if let Some(i) = bad {
            let account = i / self.n_goods;
            let detail = format!(
                "account {account} good {} holds {}",
                i % self.n_goods,
                self.goods[i]
            );
            return Err(Violation::new(tick, "goods sign", detail));
        }
        let span = crate::timing::span("end.ledger.totals", crate::timing::NONE);
        let closing = self.good_totals();
        drop(span);
        for (g, &close) in closing.iter().enumerate() {
            let (open, made, gone) = (self.opening[g], self.created[g], self.destroyed[g]);
            let gap = close - (open + made - gone);
            if gap.abs() > GOODS_TOLERANCE * (open + made + gone).max(1.0) {
                let detail = format!(
                    "good {g}: opening {open} + created {made} - destroyed {gone} != closing {close}"
                );
                return Err(Violation::new(tick, "goods", detail));
            }
        }
        Ok(())
    }
}

impl Encode for Ledger {
    /// Each account's kind, then its balance as `i64` (narrow) or `i128` (wide).
    fn encode(&self, e: &mut Encoder) {
        e.count(self.n_goods);
        e.bools(&self.wide);
        for (&m, &wide) in self.money.iter().zip(&self.wide) {
            if wide {
                e.i128(m);
            } else {
                e.i64(i64::try_from(m).expect("narrow balance within i64"));
            }
        }
        e.f64s(&self.goods);
        e.bools(&self.open);
    }
}

impl Decode for Ledger {
    fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        Self::decode_inner(d, None)
    }
}

// Without any holdings or a known dimension, cap the three per-good scratch buffers.
const EMPTY_LEDGER_SCRATCH_BYTES: usize = 1 << 20;

fn decode_scratch<T: Default + Clone>(len: usize) -> Result<Vec<T>, DecodeError> {
    let mut scratch = Vec::new();
    scratch
        .try_reserve_exact(len)
        .map_err(|_| DecodeError("cannot allocate ledger scratch".into()))?;
    scratch.resize(len, T::default());
    Ok(scratch)
}

impl Ledger {
    /// Decodes a ledger and checks its goods count against the restoring world's dimension.
    pub fn decode_with_goods(d: &mut Decoder, n_goods: usize) -> Result<Self, DecodeError> {
        Self::decode_inner(d, Some(n_goods))
    }

    fn decode_inner(d: &mut Decoder, expected_goods: Option<usize>) -> Result<Self, DecodeError> {
        let n_goods = d.count()?;
        if let Some(expected) = expected_goods
            && n_goods != expected
        {
            return Err(DecodeError(format!(
                "ledger goods count: {n_goods} entries, want {expected}"
            )));
        }
        let wide = d.bools()?;
        let n = wide.len();
        let money = wide
            .iter()
            .map(|&wide| {
                if wide {
                    d.i128()
                } else {
                    d.i64().map(i128::from)
                }
            })
            .collect::<Result<_, _>>()?;
        let goods = d.f64s()?;
        let open = d.bools()?;
        if open.len() != n || n.checked_mul(n_goods) != Some(goods.len()) {
            return Err(DecodeError("ledger column lengths disagree".into()));
        }
        if expected_goods.is_none()
            && n == 0
            && n_goods > EMPTY_LEDGER_SCRATCH_BYTES / (3 * size_of::<f64>())
        {
            return Err(DecodeError(
                "empty ledger exceeds goods scratch limit".into(),
            ));
        }
        Ok(Self {
            n_goods,
            money,
            wide,
            goods,
            open,
            journal: Journal::default(),
            tracked: 0,
            tally: decode_scratch(n)?,
            tallied: usize::MAX,
            created: decode_scratch(n_goods)?,
            destroyed: decode_scratch(n_goods)?,
            opening: decode_scratch(n_goods)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn empty_ledger_requires_a_known_dimension_above_the_scratch_limit() {
        let limit = EMPTY_LEDGER_SCRATCH_BYTES / (3 * size_of::<f64>());
        let canonical = crate::snapshot::canonical;
        let decode = crate::snapshot::decode_canonical::<Ledger>;
        let supported = Ledger::new(limit);
        assert_eq!(decode(&canonical(0, &supported)).unwrap().1, supported);

        let larger = Ledger::new(limit + 1);
        let bytes = canonical(0, &larger);
        assert!(decode(&bytes).is_err());
        let restore =
            |n| crate::snapshot::decode_canonical_with(&bytes, |d| Ledger::decode_with_goods(d, n));
        assert_eq!(restore(limit + 1).unwrap().1, larger);
        assert!(restore(limit).is_err());
    }

    #[test]
    fn blocks_destroy_what_one_draw_after_another_does() {
        let mut one = Ledger::new(2);
        let ids: Vec<AccountId> = (0..7).map(|_| one.open()).collect();
        for (i, &a) in ids.iter().enumerate() {
            one.create(a, 0, 1.0 + i as f64 / 3.0);
            one.create(a, 1, 0.7);
        }
        // holders 0 to 2 are accounts 1, 3 and 5
        let account = |holder: usize| ids[2 * holder + 1];
        let blocks = [
            vec![(0, 0, 0.1), (0, 1, 0.2), (1, 0, 0.3), (1, 0, 0.7)],
            vec![],
            vec![(2, 1, 0.6)],
        ];
        let mut all = one.clone();
        for &(holder, good, qty) in blocks.iter().flatten() {
            one.destroy(account(holder), good, qty);
        }
        all.destroy_blocks(&blocks, account);
        assert_eq!(one, all);
    }

    #[test]
    fn tally_is_the_journal_sum_of_tracked_flows() {
        let mut l = Ledger::new(1);
        let ids: Vec<AccountId> = (0..4).map(|_| l.open()).collect();
        l.track(&[Flow(1), Flow(3)], usize::MAX);
        l.begin_tick();
        let entry = |flow, f: usize, t: usize, amount| Entry {
            flow: Flow(flow),
            from: ids[f],
            to: ids[t],
            amount,
        };
        l.transfer(Flow(1), ids[0], ids[1], 9);
        l.transfer(Flow(2), ids[1], ids[2], 4);
        let block = [entry(3, 2, 0, 5), entry(2, 0, 3, 8), entry(1, 3, 1, -2)];
        l.post_all(&[&block, &block[..1]], &mut PostScratch::default());
        for &a in &ids {
            let want: i128 = l
                .journal()
                .iter()
                .filter(|e| [Flow(1), Flow(3)].contains(&e.flow))
                .map(|e| {
                    let x = i128::from(e.amount);
                    i128::from(e.to == a) * x - i128::from(e.from == a) * x
                })
                .sum();
            assert_eq!(l.tally(a), want, "account {a:?}");
        }
        l.begin_tick();
        assert!(ids.iter().all(|&a| l.tally(a) == 0));
    }

    #[test]
    fn columns_are_goods_operations_in_turn() {
        let (mut a, mut b) = (Ledger::new(3), Ledger::new(3));
        let ids: Vec<AccountId> = (0..4).map(|_| (a.open(), b.open()).0).collect();
        for l in [&mut a, &mut b] {
            l.begin_tick();
            l.create(ids[0], 1, 2.5);
            l.create(ids[2], 0, 0.75);
        }
        let ops = [(0, 1, 0.3), (1, 3, 0.1), (2, 2, 0.0), (3, 0, 1e-17)];
        for &(f, t, q) in &ops {
            for g in 0..2 {
                a.ship(ids[f], ids[t], g, q);
                a.destroy(ids[t], g, q / 3.0);
                a.create(ids[f], g, q * 0.7);
            }
        }
        let mut cols = Vec::new();
        b.take_columns(0..2, &mut cols);
        for c in &mut cols {
            for &(f, t, q) in &ops {
                c.ship(ids[f], ids[t], q);
                c.destroy(ids[t], q / 3.0);
                c.create(ids[f], q * 0.7);
            }
        }
        b.put_columns(&cols);
        assert_eq!(a, b);
    }

    #[test]
    fn province_slices_are_the_provinces_in_turn() {
        let (mut a, mut b) = (Ledger::new(2), Ledger::new(2));
        let ids: Vec<AccountId> = (0..6).map(|_| (a.open(), b.open()).0).collect();
        let flow = Flow(1);
        for l in [&mut a, &mut b] {
            l.begin_tick();
            l.track(&[flow], usize::MAX);
            l.transfer(Flow(0), ids[0], ids[1], 7);
        }
        // province p: pop p, enterprise 2 + p, market 4 + p; quantities are dyadic, so the
        // partial sums equal the running ones
        let runs: Vec<[std::ops::Range<usize>; 3]> = (0..2)
            .map(|p| [p..p + 1, 2 + p..3 + p, 4 + p..5 + p])
            .collect();
        // (from, to, good, quantity) goods moves, then (from, to, amount) payments
        let work = |p: usize| {
            let (pop, ent, mkt) = (p, 2 + p, 4 + p);
            (
                vec![(ent, mkt, 0, 0.5 * (p + 1) as f64), (mkt, ent, 1, 0.25)],
                vec![(mkt, ent, 10 + p as i64), (ent, pop, 3)],
            )
        };
        for p in 0..2 {
            let (goods, pays) = work(p);
            for (f, t, g, q) in goods {
                a.create(ids[f], g, q);
                a.ship(ids[f], ids[t], g, q);
                a.destroy(ids[t], g, q / 2.0);
            }
            for (f, t, x) in pays {
                a.transfer(flow, ids[f], ids[t], x);
            }
        }
        let mut slices = b.province_slices(&runs);
        for (p, s) in slices.iter_mut().enumerate() {
            let (goods, pays) = work(p);
            for (f, t, g, q) in goods {
                s.create(ids[f], g, q);
                s.ship(ids[f], ids[t], g, q);
                s.destroy(ids[t], g, q / 2.0);
            }
            for (f, t, x) in pays {
                s.transfer(flow, ids[f], ids[t], x);
            }
        }
        let done = slices.into_iter().map(ProvinceLedger::finish).collect();
        b.put_province_slices(done);
        assert_eq!(a, b);
        assert_eq!(a.journal().len(), 5);
    }

    #[test]
    fn settled_payments_are_transfers_in_turn() {
        let (mut a, mut b) = (Ledger::new(1), Ledger::new(1));
        let ids: Vec<AccountId> = (0..6).map(|_| (a.open(), b.open()).0).collect();
        // two tasks with accounts 1 and 2, and 4; the others are shared
        let runs = [[1..3, 0..0, 0..0], [4..5, 0..0, 0..0]];
        let pays = [
            vec![
                (1, 0, 0, 9),
                (1, 1, 5, 4),
                (0, 2, 0, -3),
                (1, 5, 2, 6),
                (1, 0, 5, 2),
                (1, 1, 2, 0),
            ],
            vec![(1, 4, 0, 5), (0, 5, 4, 8)],
        ];
        for l in [&mut a, &mut b] {
            l.begin_tick();
            l.track(&[Flow(1)], 5);
        }
        let mut slices = b.province_slices(&runs);
        for (slice, pays) in slices.iter_mut().zip(&pays) {
            for &(flow, f, t, x) in pays {
                slice.settle(Flow(flow), ids[f], ids[t], x);
                if x != 0 {
                    a.transfer(Flow(flow), ids[f], ids[t], x);
                }
            }
        }
        assert_eq!(slices[0].money_wide(ids[2]), 9);
        let done = slices.into_iter().map(ProvinceLedger::finish).collect();
        b.put_province_slices(done);
        assert_eq!(a, b);
        assert_eq!(a.journal().len(), 7);
        assert!(ids[..5].iter().all(|&i| a.tally(i) == b.tally(i)));
    }

    #[test]
    fn post_is_transfer_in_turn() {
        let (mut a, mut b) = (Ledger::new(1), Ledger::new(1));
        let ids: Vec<AccountId> = (0..3).map(|_| (a.open(), b.open()).0).collect();
        let entries = [(0, 1, 5), (1, 2, -3), (2, 0, 7), (0, 2, 0)].map(|(f, t, amount)| Entry {
            flow: Flow(4),
            from: ids[f],
            to: ids[t],
            amount,
        });
        for e in &entries {
            a.transfer(e.flow, e.from, e.to, e.amount);
        }
        b.post(&entries, &mut PostScratch::default());
        assert_eq!(a, b);
    }

    #[test]
    fn post_over_several_chunks_is_transfer_in_turn() {
        let n = 1000;
        let (mut a, mut b) = (Ledger::new(1), Ledger::new(1));
        let ids: Vec<AccountId> = (0..n).map(|_| (a.open(), b.open()).0).collect();
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut scratch = PostScratch::default();
        // three and a half chunks, then one chunk on the same scratch
        for len in [7 * POST_CHUNK / 2, POST_CHUNK / 3] {
            let entries: Vec<Entry> = (0..len)
                .map(|_| Entry {
                    flow: Flow(4),
                    from: ids[next() as usize % n],
                    to: ids[next() as usize % n],
                    amount: (next() % 2_000_001) as i64 - 1_000_000,
                })
                .collect();
            for e in &entries {
                a.transfer(e.flow, e.from, e.to, e.amount);
            }
            b.post(&entries, &mut scratch);
            assert_eq!(a, b);
        }
        assert!(scratch.deltas.iter().flatten().all(|&d| d == 0));
    }

    #[test]
    fn post_all_is_post_of_each_block_in_turn() {
        // more accounts than one apply task takes, and blocks across chunk boundaries
        let n = 3 * ACCOUNT_CHUNK + 5;
        let (mut a, mut b) = (Ledger::new(1), Ledger::new(1));
        let ids: Vec<AccountId> = (0..n)
            .map(|i| (a.open_as(i % 9 == 0), b.open_as(i % 9 == 0)).0)
            .collect();
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let blocks: Vec<Vec<Entry>> = [POST_CHUNK + 3, 0, POST_CHUNK / 2, 2 * POST_CHUNK]
            .iter()
            .map(|&len| {
                (0..len)
                    .map(|_| Entry {
                        flow: Flow(2),
                        from: ids[next() as usize % n],
                        to: ids[next() as usize % n],
                        amount: (next() % 2_000_001) as i64 - 1_000_000,
                    })
                    .collect()
            })
            .collect();
        let (mut sa, mut sb) = (PostScratch::default(), PostScratch::default());
        for block in &blocks {
            a.post(block, &mut sa);
        }
        let refs: Vec<&[Entry]> = blocks.iter().map(|b| &b[..]).collect();
        b.post_all(&refs, &mut sb);
        assert_eq!(a, b);
        assert!(sb.deltas.iter().flatten().all(|&d| d == 0));
    }

    #[test]
    fn post_after_an_overflow_starts_from_clean_sums() {
        let mut ledger = Ledger::new(1);
        let (x, y) = (ledger.open(), ledger.open());
        let entry = |amount| Entry {
            flow: Flow(4),
            from: x,
            to: y,
            amount,
        };
        let mut scratch = PostScratch::default();
        let overflow = [entry(5), entry(i64::MAX)];
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ledger.clone().post(&overflow, &mut scratch)
        }));
        assert!(caught.is_err() && scratch.dirty);
        let mut want = ledger.clone();
        want.transfer(Flow(4), x, y, 3);
        ledger.post(&[entry(3)], &mut scratch);
        assert_eq!(ledger, want);
        assert!(!scratch.dirty && scratch.deltas.iter().flatten().all(|&d| d == 0));
    }

    #[derive(Debug, Clone)]
    enum Op {
        Transfer(usize, usize, i64),
        Ship(usize, usize, f64),
        Create(usize, f64),
        Destroy(usize, f64),
    }

    fn op() -> impl Strategy<Value = Op> {
        prop_oneof![
            (0..6usize, 0..6usize, -1_000_000i64..1_000_000)
                .prop_map(|(a, b, x)| Op::Transfer(a, b, x)),
            (0..6usize, 0..6usize, 0.0..1.0f64).prop_map(|(a, b, f)| Op::Ship(a, b, f)),
            (0..6usize, 0.0..1e6f64).prop_map(|(a, q)| Op::Create(a, q)),
            (0..6usize, 0.0..1.0f64).prop_map(|(a, f)| Op::Destroy(a, f)),
        ]
    }

    proptest! {
        #[test]
        fn random_operations_conserve_money_and_goods(ops in proptest::collection::vec(op(), 0..300)) {
            let mut l = Ledger::new(2);
            let accts: Vec<AccountId> = (0..6).map(|_| l.open()).collect();
            l.begin_tick();
            for (i, op) in ops.into_iter().enumerate() {
                let g = i % 2;
                match op {
                    Op::Transfer(a, b, x) => l.transfer(Flow(0), accts[a], accts[b], x),
                    // Ship and destroy a fraction of the holding so goods stay non-negative.
                    Op::Ship(a, b, f) => { let q = f * l.goods(accts[a], g); l.ship(accts[a], accts[b], g, q) }
                    Op::Create(a, q) => l.create(accts[a], g, q),
                    Op::Destroy(a, f) => { let q = f * l.goods(accts[a], g); l.destroy(accts[a], g, q) }
                }
            }
            prop_assert!(l.check(0).is_ok(), "{:?}", l.check(0));
            let mut e = Encoder::default();
            l.encode(&mut e);
            let bytes = e.into_bytes();
            let back = Ledger::decode(&mut Decoder::new(&bytes)).unwrap();
            prop_assert_eq!((&back.money, &back.goods, &back.open), (&l.money, &l.goods, &l.open));
        }
    }

    #[test]
    fn unlogged_goods_are_caught() {
        let mut l = Ledger::new(1);
        let a = l.open();
        l.begin_tick();
        *l.slot(a, 0) += 5.0;
        assert_eq!(l.check(3).unwrap_err().invariant, "goods");
    }

    #[test]
    fn begin_tick_carrying_keeps_one_flow_of_the_journal() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        l.transfer(Flow(1), a, b, 5);
        l.transfer(Flow(2), b, a, 3);
        l.transfer(Flow(1), a, b, 2);
        l.begin_tick_carrying(Flow(1), 0);
        let kept: Vec<i64> = l.journal().iter().map(|e| e.amount).collect();
        assert_eq!(kept, [5, 2]);
        assert!(l.journal().iter().all(|e| e.flow == Flow(1)));
        assert_eq!((l.money(a), l.money(b)), (-4, 4));
        l.begin_tick();
        assert_eq!(l.journal().iter().count(), 0);
    }

    /// Entries of the carried flow before `from`, the tick just ended's, are not carried
    /// again: a carry, a tick, and a second boundary keep only the second boundary's postings,
    /// every one of them.
    #[test]
    fn begin_tick_carrying_keeps_only_the_postings_from_the_boundary() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        l.transfer(Flow(1), a, b, 5);
        l.begin_tick_carrying(Flow(1), 0);
        l.transfer(Flow(2), b, a, 3);
        let from = l.journal().len();
        l.transfer(Flow(1), a, b, 7);
        l.transfer(Flow(2), b, a, 1);
        l.transfer(Flow(1), b, a, 2);
        l.begin_tick_carrying(Flow(1), from);
        let kept: Vec<i64> = l.journal().iter().map(|e| e.amount).collect();
        assert_eq!(kept, [7, 2]);
        l.begin_tick_carrying(Flow(1), l.journal().len());
        assert!(l.journal().is_empty());
        assert_eq!((l.money(a), l.money(b)), (-6, 6));
    }

    /// Blocks made elsewhere don't pile up in the pool from tick to tick.
    #[test]
    fn the_pool_keeps_what_a_tick_asks_for() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        let entry = Entry {
            flow: Flow(1),
            from: a,
            to: b,
            amount: 1,
        };
        for _ in 0..100 {
            l.begin_tick();
            l.transfer(Flow(2), a, b, 1);
            (0..3).for_each(|_| l.post_block(vec![entry; 8]));
            l.transfer(Flow(2), b, a, 1);
        }
        assert_eq!(l.journal.blocks.len(), 5);
        assert!(l.journal.pool.len() <= 2, "{}", l.journal.pool.len());
    }

    /// A large block that comes at another place each tick doesn't leave every buffer large.
    #[test]
    fn the_pool_stays_as_large_as_the_blocks_of_a_tick() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        let entry = Entry {
            flow: Flow(1),
            from: a,
            to: b,
            amount: 1,
        };
        let mut scratch = PostScratch::default();
        for t in 0..64 {
            l.begin_tick();
            for i in 0..16 {
                let n = if i == t % 16 { 10_000 } else { 10 };
                l.post(&vec![entry; n], &mut scratch);
            }
            let held: usize = l.journal.blocks.iter().map(Vec::capacity).sum();
            assert!(held < 5 * l.journal().len(), "tick {t}: {held}");
        }
    }

    /// With the first accounts tallied only, their tallies are those of a full tally, in serial,
    /// posted and province transfers.
    #[test]
    fn a_tally_of_the_first_accounts_is_the_full_tally_there() {
        let run = |kept: usize| {
            let mut l = Ledger::new(1);
            let ids: Vec<AccountId> = (0..6).map(|_| l.open()).collect();
            l.track(&[Flow(1)], kept);
            l.begin_tick();
            l.transfer(Flow(1), ids[4], ids[0], 7);
            l.transfer(Flow(1), ids[1], ids[5], 3);
            l.transfer(Flow(2), ids[4], ids[1], 9);
            let entries = [(5, 1, 11), (3, 4, 2), (0, 2, 4)].map(|(f, t, amount)| Entry {
                flow: Flow(1),
                from: ids[f],
                to: ids[t],
                amount,
            });
            l.post(&entries, &mut PostScratch::default());
            let ranges = [[0..1, 2..4, 5..6], [1..2, 4..5, 0..0]];
            let mut slices = l.province_slices(&ranges);
            slices[0].transfer(Flow(1), ids[5], ids[0], 20);
            slices[1].transfer(Flow(1), ids[4], ids[1], 30);
            let done = slices.into_iter().map(ProvinceLedger::finish).collect();
            l.put_province_slices(done);
            let tallies: Vec<i128> = ids[..kept.min(6)].iter().map(|&a| l.tally(a)).collect();
            (tallies, l.money)
        };
        let (all, money) = run(usize::MAX);
        assert_eq!(all.iter().sum::<i128>(), 0);
        for kept in 0..6 {
            let (first, same) = run(kept);
            assert_eq!(first, all[..kept]);
            assert_eq!(same, money);
        }
    }

    /// A collection is its transfers in turn, whether the ledger is taken back in between or not.
    #[test]
    fn a_collection_is_transfer_in_turn() {
        let world = || {
            let mut l = Ledger::new(1);
            let ids: Vec<AccountId> = (0..5)
                .map(|i| if i < 2 { l.open_wide() } else { l.open() })
                .collect();
            l.track(&[Flow(1)], 4);
            l.begin_tick();
            (l, ids)
        };
        let payments = [
            (1, 2, 0, 5),
            (2, 3, 1, 7),
            (1, 4, 1, 0),
            (1, 4, 0, -3),
            (2, 2, 0, 9),
        ];
        let (mut one, ids) = world();
        for (flow, from, k, amount) in payments {
            if amount != 0 {
                one.transfer(Flow(flow), ids[from], ids[k], amount);
            }
        }
        for stop in 0..=payments.len() {
            let (mut l, ids) = world();
            let mut into = l.collect([ids[0], ids[1]]);
            for (j, (flow, from, k, amount)) in payments.into_iter().enumerate() {
                if j == stop {
                    into.ledger();
                }
                into.pay(Flow(flow), ids[from], k, amount);
            }
            drop(into);
            assert!(l == one, "ledger taken back before payment {stop}");
        }
    }

    /// A carried entry of a tracked flow is in the new tick's tally, as the journal is, with
    /// the money it moved not moved again.
    #[test]
    fn begin_tick_carrying_keeps_the_tally_of_a_tracked_flow() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        l.track(&[Flow(1)], usize::MAX);
        l.transfer(Flow(1), a, b, 5);
        l.transfer(Flow(2), b, a, 3);
        l.begin_tick_carrying(Flow(1), 0);
        assert_eq!((l.tally(a), l.tally(b)), (-5, 5));
        assert_eq!((l.money(a), l.money(b)), (-2, 2));
        l.begin_tick();
        assert_eq!((l.tally(a), l.tally(b)), (0, 0));
    }

    #[test]
    fn negative_goods_are_caught() {
        let mut l = Ledger::new(1);
        let (a, b) = (l.open(), l.open());
        l.begin_tick();
        l.ship(a, b, 0, 1.0);
        assert_eq!(l.check(0).unwrap_err().invariant, "goods sign");
    }

    #[test]
    fn the_first_bad_holding_by_index_is_reported_and_totals_match_fixed_sum() {
        let mut l = Ledger::new(3);
        let ids: Vec<_> = (0..5000).map(|_| l.open()).collect();
        for (i, &a) in ids.iter().enumerate() {
            for g in 0..3 {
                *l.slot(a, g) = ((i * 31 + g * 7) % 101) as f64 * 0.1 + 1e-12 * i as f64;
            }
        }
        for g in 0..3 {
            let col: Vec<f64> = (0..5000).map(|a| l.goods[a * 3 + g]).collect();
            assert_eq!(
                l.good_totals()[g].to_bits(),
                crate::reduce::fixed_sum(&col).to_bits()
            );
        }
        *l.slot(ids[4000], 1) = -1.0;
        *l.slot(ids[2500], 2) = f64::NAN;
        *l.slot(ids[2500], 0) = -2.0;
        l.begin_tick();
        let v = l.check(0).unwrap_err();
        assert_eq!(v.invariant, "goods sign");
        assert!(v.to_string().contains("account 2500 good 0"), "{v}");
    }

    #[test]
    fn corrupted_money_is_caught() {
        let mut l = Ledger::new(0);
        let a = l.open();
        l.money[a.0 as usize] = 1;
        assert_eq!(l.check(0).unwrap_err().invariant, "money");
    }

    /// A wide account holds beyond i64 and round-trips through the codec; a narrow one panics
    /// at the transfer that would take it past i64, in `transfer` and in `post`.
    #[test]
    fn wide_accounts_hold_beyond_i64() {
        let mut l = Ledger::new(1);
        let mint = l.open_wide();
        let pops: Vec<AccountId> = (0..3).map(|_| l.open()).collect();
        for &a in &pops {
            l.transfer(Flow(0), mint, a, i64::MAX);
        }
        assert_eq!(l.money_wide(mint), -3 * i128::from(i64::MAX));
        assert!(l.is_wide(mint) && !l.is_wide(pops[0]));
        assert!(l.check(0).is_ok());
        let mut e = Encoder::default();
        l.encode(&mut e);
        let bytes = e.into_bytes();
        let back = Ledger::decode(&mut Decoder::new(&bytes)).unwrap();
        assert_eq!((&back.money, &back.wide), (&l.money, &l.wide));
        let caught = std::panic::catch_unwind(|| l.money(mint));
        assert!(caught.is_err());
    }

    /// The detail of the [`crate::invariant::Overflow`] `f` raises.
    fn overflow_of(f: impl FnOnce()) -> String {
        let p = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_err();
        p.downcast::<crate::invariant::Overflow>()
            .expect("an overflow")
            .0
    }

    #[test]
    fn narrow_side_of_a_transfer_overflows_loudly() {
        let mut l = Ledger::new(0);
        let (mint, a) = (l.open_wide(), l.open());
        l.transfer(Flow(0), mint, a, i64::MAX);
        let detail = overflow_of(|| l.transfer(Flow(0), mint, a, 1));
        assert_eq!(detail, "ledger overflow");
    }

    #[test]
    fn narrow_side_of_a_post_overflows_loudly() {
        let mut l = Ledger::new(0);
        let (mint, a) = (l.open_wide(), l.open());
        let entry = |amount| Entry {
            flow: Flow(0),
            from: mint,
            to: a,
            amount,
        };
        let detail =
            overflow_of(|| l.post(&[entry(i64::MAX), entry(1)], &mut PostScratch::default()));
        assert_eq!(detail, "ledger overflow");
    }

    #[test]
    #[should_panic(expected = "with money")]
    fn closing_a_funded_account_panics() {
        let mut l = Ledger::new(0);
        let (a, b) = (l.open(), l.open());
        l.transfer(Flow(0), a, b, 1);
        l.close(b);
    }

    /// A wide pool whose tracked flows in one tick pass `i64` either way, through `transfer`,
    /// `post_all` and a province's slices, as a dividend pool's do in a runaway: no account's
    /// tally panics (it did at `i64`, #1446), the pool's tally is its exact gross net, and each
    /// pop's tally is still the income it was paid.
    #[test]
    fn a_wide_pool_tallies_past_i64_and_pops_read_their_income() {
        let mut l = Ledger::new(0);
        let pops: Vec<AccountId> = (0..2).map(|_| l.open()).collect();
        let (firm, pool, mint) = (l.open_wide(), l.open_wide(), l.open_wide());
        let paid = Flow(1);
        l.track(&[paid], usize::MAX);
        l.begin_tick();
        let big = i64::MAX;
        // the firm pays the pool `big` four times (serially, then in one posted block), the
        // pool pays most of it on to the mint, and both pops are paid through a province
        l.transfer(Flow(0), mint, firm, big);
        l.transfer(Flow(0), mint, firm, big);
        l.transfer(Flow(0), mint, firm, big);
        l.transfer(Flow(0), mint, firm, big);
        l.transfer(paid, firm, pool, big);
        l.transfer(paid, firm, pool, big);
        let entry = |from, to, amount| Entry {
            flow: paid,
            from,
            to,
            amount,
        };
        let block = [entry(firm, pool, big), entry(firm, pool, big)];
        l.post_all(&[&block], &mut PostScratch::default());
        assert_eq!(l.tally(pool), 4 * i128::from(big));
        assert_eq!(l.tally(firm), -4 * i128::from(big));
        let payout = [entry(pool, mint, big), entry(pool, mint, big - 10)];
        l.post_all(&[&payout], &mut PostScratch::default());
        // one province: the pops and the pool
        let mut slices = l.province_slices(&[[0..2, 3..4, 0..0]]);
        slices[0].transfer(paid, pool, pops[0], 3);
        slices[0].transfer(paid, pool, pops[1], 7);
        slices[0].transfer(paid, pops[1], pool, 2);
        let done = slices.into_iter().map(ProvinceLedger::finish).collect();
        l.put_province_slices(done);
        assert_eq!(l.tally(pool), 2 * i128::from(big) + 10 - 8);
        assert_eq!(l.money_wide(pool), l.tally(pool));
        assert_eq!(l.tally(mint), 2 * i128::from(big) - 10);
        assert_eq!((l.tally(pops[0]), l.tally(pops[1])), (3, 5));
        assert_eq!((l.money(pops[0]), l.money(pops[1])), (3, 5));
        assert!(l.check(0).is_ok());
        l.begin_tick();
        assert!(
            [firm, pool, mint, pops[0], pops[1]]
                .iter()
                .all(|&a| l.tally(a) == 0)
        );
    }
}

/// Bounded model checks of the money identities (#911), run by `scripts/kani.sh`.
#[cfg(kani)]
mod verification {
    use super::*;

    const N: usize = 3;
    const STEPS: usize = 2;
    /// Amount bound of the conservation check: no sum of `STEPS` such amounts leaves `i64`, so
    /// the overflow panic (checked by `moved_is_exact_within_range`) does not cut the run.
    const BOUND: i64 = 1 << 60;

    fn in_range(balance: i128, wide: bool) -> bool {
        wide || i64::try_from(balance).is_ok()
    }

    fn fits(balance: i128, wide: bool, delta: i128) -> bool {
        balance
            .checked_add(delta)
            .is_some_and(|next| in_range(next, wide))
    }

    /// Where the sum fits the account's kind, `moved` returns it exactly.
    #[kani::proof]
    fn moved_is_exact_within_range() {
        let (balance, wide, delta): (i128, bool, i128) = (kani::any(), kani::any(), kani::any());
        kani::assume(in_range(balance, wide) && fits(balance, wide, delta));
        assert_eq!(moved(balance, wide, delta), balance + delta);
    }

    /// Where it does not, `moved` panics: a balance never wraps or leaves its kind's range.
    #[kani::proof]
    #[kani::should_panic]
    fn moved_out_of_range_panics() {
        let (balance, wide, delta): (i128, bool, i128) = (kani::any(), kani::any(), kani::any());
        kani::assume(in_range(balance, wide) && !fits(balance, wide, delta));
        moved(balance, wide, delta);
    }

    /// Transfers among accounts of either kind: the balances sum to zero, each balance is its
    /// credits less its debits, and the tally of the tracked flow is that net over its entries.
    #[kani::proof]
    #[kani::unwind(4)]
    fn transfers_conserve_money() {
        let mut l = Ledger::new(0);
        let ids: [AccountId; N] =
            std::array::from_fn(|_| if kani::any() { l.open_wide() } else { l.open() });
        l.track(&[Flow(1)], usize::MAX);
        let (mut net, mut tracked) = ([0i128; N], [0i128; N]);
        for _ in 0..STEPS {
            let (f, t, amount): (usize, usize, i64) = (kani::any(), kani::any(), kani::any());
            kani::assume(f < N && t < N && -BOUND <= amount && amount <= BOUND);
            let flow = Flow(u16::from(kani::any::<bool>()));
            l.transfer(flow, ids[f], ids[t], amount);
            net[f] -= i128::from(amount);
            net[t] += i128::from(amount);
            if flow.0 == 1 {
                tracked[f] -= i128::from(amount);
                tracked[t] += i128::from(amount);
            }
        }
        assert_eq!(ids.iter().map(|&a| l.money_wide(a)).sum::<i128>(), 0);
        for i in 0..N {
            assert_eq!(l.money_wide(ids[i]), net[i]);
            assert_eq!(l.tally(ids[i]), tracked[i]);
        }
        assert_eq!(l.journal().len(), STEPS);
    }

    /// The tally is the net tracked amount exactly at any amounts, between wide accounts whose
    /// balances do not bound it, past `i64` included: it no longer panics where `i64` would
    /// overflow (#1446).
    #[kani::proof]
    fn tally_is_exact_at_any_amounts() {
        let (x, y): (i64, i64) = (kani::any(), kani::any());
        let mut l = Ledger::new(0);
        let (a, b) = (l.open_wide(), l.open_wide());
        l.track(&[Flow(0)], usize::MAX);
        l.transfer(Flow(0), a, b, x);
        l.transfer(Flow(0), a, b, y);
        assert_eq!(l.tally(a), -i128::from(x) - i128::from(y));
        assert_eq!(l.tally(b), i128::from(x) + i128::from(y));
    }

    /// Bound of [`credit_and_debit_are_exact_within_reach`]: 2^63 entries of the largest
    /// amount, far more than one tick posts, keep a tally within it.
    const REACH: i128 = 1 << 126;

    /// `credit` and `debit` are exact wherever the tally is within `REACH`, so leaving `i128`
    /// takes more than 2^63 entries on one account.
    #[kani::proof]
    fn credit_and_debit_are_exact_within_reach() {
        let (tally, amount): (i128, i64) = (kani::any(), kani::any());
        kani::assume(-REACH <= tally && tally <= REACH);
        assert_eq!(credit(tally, amount), tally + i128::from(amount));
        assert_eq!(debit(tally, amount), tally - i128::from(amount));
    }

    /// Where the sum leaves `i128`, `credit` panics: a tally never wraps.
    #[kani::proof]
    #[kani::should_panic]
    fn credit_out_of_range_panics() {
        let (tally, amount): (i128, i64) = (kani::any(), kani::any());
        kani::assume(tally.checked_add(i128::from(amount)).is_none());
        credit(tally, amount);
    }
}
