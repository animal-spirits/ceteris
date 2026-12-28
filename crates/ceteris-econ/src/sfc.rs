//! Sector balance sheets and the stock-flow-consistent matrices (P5 Branch A1, spec/09 9.1,
//! `specs/money/SPEC.md`). Positions are signed `i128` minor units: assets positive, liabilities
//! negative, so every instrument row sums to zero across sectors.
//!
//! [`LedgerView`] derives one pair of matrices per state from the ledger and its journal every
//! tick (RFC 0453, ADR 0626): a view of the run, not state. The ledger's money is the currency
//! row; a central bank's reserve account, numeraire money in the ledger, is the official reserves
//! row, valued at the exchange rate (RFC 0454); with banks on, term loans and the deposits that
//! fund them are their rows (RFC 0589), and an overdraft stays in the currency row; the other instrument rows are zero until their
//! branches land, but for the reserve leg of an issue of money, which the view carries.

use ceteris_core::ledger::{AccountId, Flow, Ledger};

use crate::world::{
    DEPOSIT, DIVIDEND, EXPORT_TAX, EconWorld, FINAL_DEMAND, FOREIGN_DIVIDEND, GOV_DEBT,
    GOV_INTEREST, GOV_TRANSFER, INTEREST as LOAN_INTEREST, LOAN, MINT, MONEY_SCALE, ONE_OFF,
    PURCHASE, REBATE, RESCUE, RESERVES, SALE, TARIFF, TAX, TRADE, TRANSFER, WAGE, WRITE_OFF,
};

/// Households, enterprises, banks, government, central bank, rest of world.
pub const N_SECTOR: usize = 6;
pub const HOUSEHOLDS: usize = 0;
pub const ENTERPRISES: usize = 1;
pub const BANKS: usize = 2;
pub const GOVERNMENT: usize = 3;
pub const CENTRAL_BANK: usize = 4;
pub const ROW: usize = 5;

/// Cash and reserves, deposits, loans, bonds, equity, official FX reserves.
pub const N_INSTRUMENT: usize = 6;
pub const CURRENCY: usize = 0;
pub const DEPOSITS: usize = 1;
pub const LOANS: usize = 2;
pub const BONDS: usize = 3;
pub const EQUITY: usize = 4;
pub const FX_RESERVES: usize = 5;

/// Current-account flows of the transactions-flow matrix, and capital transfers.
pub const N_FLOW: usize = 9;
pub const CONSUMPTION: usize = 0;
pub const WAGES: usize = 1;
pub const TAXES: usize = 2;
pub const TRANSFERS: usize = 3;
pub const INTEREST: usize = 4;
pub const DIVIDENDS: usize = 5;
pub const INVESTMENT: usize = 6;
pub const NET_EXPORTS: usize = 7;
/// Owners covering losses beyond an enterprise's cap: transfers to cover deficits accumulated
/// over more than one period are capital transfers (GFSM 2014 6.124; 2025 SNA 11.239).
pub const CAPITAL_TRANSFERS: usize = 8;

/// One agent-level claim: the holder's asset and the issuer's liability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claim {
    pub instrument: usize,
    pub holder: usize,
    pub issuer: usize,
    pub amount: i128,
}

/// Balance-sheet matrix, `positions[instrument][sector]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BalanceSheets {
    pub positions: [[i128; N_SECTOR]; N_INSTRUMENT],
}

impl BalanceSheets {
    /// Aggregate agent claims into the sector matrix, in slice order.
    pub fn from_claims(claims: &[Claim]) -> Self {
        let mut b = Self::default();
        for c in claims {
            b.positions[c.instrument][c.holder] += c.amount;
            b.positions[c.instrument][c.issuer] -= c.amount;
        }
        b
    }

    /// Net financial worth of a sector (column sum).
    pub fn net_financial(&self, sector: usize) -> i128 {
        self.positions.iter().map(|row| row[sector]).sum()
    }

    /// Every instrument row sums to zero: each asset is someone's liability.
    pub fn rows_close(&self) -> bool {
        self.positions
            .iter()
            .all(|row| row.iter().sum::<i128>() == 0)
    }

    /// Add acquisitions of financial assets; revaluations are passed as a second matrix.
    pub fn apply(
        &mut self,
        acquired: &[[i128; N_SECTOR]; N_INSTRUMENT],
        reval: &[[i128; N_SECTOR]; N_INSTRUMENT],
    ) {
        for i in 0..N_INSTRUMENT {
            for s in 0..N_SECTOR {
                self.positions[i][s] += acquired[i][s] + reval[i][s];
            }
        }
    }
}

/// Transactions-flow matrix, `flows[flow][sector]`: receipts positive, payments negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Transactions {
    pub flows: [[i128; N_SECTOR]; N_FLOW],
}

impl Transactions {
    /// Post a payment of `amount` from `payer` to `payee` under `flow`.
    pub fn post(&mut self, flow: usize, payer: usize, payee: usize, amount: i128) {
        self.flows[flow][payer] -= amount;
        self.flows[flow][payee] += amount;
    }

    /// Every flow row sums to zero across sectors.
    pub fn rows_close(&self) -> bool {
        self.flows.iter().all(|row| row.iter().sum::<i128>() == 0)
    }

    /// Net lending of a sector: the sum of its flow column.
    pub fn net_lending(&self, sector: usize) -> i128 {
        self.flows.iter().map(|row| row[sector]).sum()
    }

    /// Every sector's net lending equals the net financial assets it acquired.
    pub fn columns_close(&self, acquired: &[[i128; N_SECTOR]; N_INSTRUMENT]) -> bool {
        (0..N_SECTOR)
            .all(|s| self.net_lending(s) == acquired.iter().map(|row| row[s]).sum::<i128>())
    }
}

/// Both matrices close for one tick: flow rows, instrument rows before and after, and columns.
pub fn closes(
    before: &BalanceSheets,
    after: &BalanceSheets,
    tx: &Transactions,
    acquired: &[[i128; N_SECTOR]; N_INSTRUMENT],
    reval: &[[i128; N_SECTOR]; N_INSTRUMENT],
) -> bool {
    let mut expect = *before;
    expect.apply(acquired, reval);
    expect == *after && after.rows_close() && tx.rows_close() && tx.columns_close(acquired)
}

/// The row of a journal entry's flow, or `None` for an exchange of money against reserves
/// ([`MINT`], [`RESERVES`]) or a claim on or of the banks ([`LOAN`], [`DEPOSIT`]) or the opening of the debt ([`GOV_DEBT`], ADR 0869), a financial transaction with no current flow, and for the scale of
/// a money stock ([`MONEY_SCALE`], ADR 0909), an other change in volume. Every flow the ledger
/// posts has one; an unknown flow is a bug (law 13).
pub fn row(flow: Flow) -> Option<usize> {
    Some(match flow {
        WAGE => WAGES,
        SALE | PURCHASE | FINAL_DEMAND => CONSUMPTION,
        TRADE => NET_EXPORTS,
        TARIFF | TAX | EXPORT_TAX => TAXES,
        DIVIDEND | FOREIGN_DIVIDEND => DIVIDENDS,
        REBATE | TRANSFER | GOV_TRANSFER | ONE_OFF => TRANSFERS,
        GOV_INTEREST | LOAN_INTEREST => INTEREST,
        WRITE_OFF | RESCUE => CAPITAL_TRANSFERS,
        MINT | RESERVES | MONEY_SCALE | LOAN | DEPOSIT | GOV_DEBT => return None,
        _ => panic!("flow {} has no row of the transactions-flow matrix", flow.0),
    })
}

/// No home state: a world account, a mint or a financier.
const WORLD: u32 = u32::MAX;

/// Where each ledger account sits, read from a world's layout and currency layer.
#[derive(Clone, Debug, PartialEq)]
struct Sectors {
    /// Per account: its home state, or [`WORLD`].
    home: Vec<u32>,
    /// Per account: its sector in its home state's matrices; [`CENTRAL_BANK`] for a mint,
    /// [`ROW`] for every other account with no home.
    sector: Vec<u8>,
    /// Per account: its currency (0 with the layer off).
    currency: Vec<u32>,
    /// Per state: its currency.
    of_state: Vec<u32>,
    /// Per currency: its states.
    members: Vec<Vec<u32>>,
    /// Per currency: its central bank's reserve account; empty with the layer off.
    reserve: Vec<AccountId>,
    /// The numeraire currency.
    numeraire: u32,
}

impl Sectors {
    fn of(w: &EconWorld) -> Self {
        let (inp, acc) = (w.inputs(), &w.layout().accounts);
        let n = w.ledger.n_accounts();
        let mut home = vec![WORLD; n];
        let mut sector = vec![ROW as u8; n];
        let mut set = |a: AccountId, c: usize, s: usize| {
            home[a.0 as usize] = c as u32;
            sector[a.0 as usize] = s as u8;
        };
        for (k, &a) in acc.pop.iter().enumerate() {
            set(a, inp.country_of(inp.pops.province[k] as usize), HOUSEHOLDS);
        }
        for (e, &a) in acc.enterprise.iter().enumerate() {
            set(
                a,
                inp.country_of(inp.enterprises.province[e] as usize),
                ENTERPRISES,
            );
        }
        for (i, &a) in acc.market.iter().enumerate() {
            set(a, inp.country_of(i), ENTERPRISES);
        }
        for (g, &a) in acc.gateway.iter().enumerate() {
            set(a, usize::from(inp.network.gateway_country[g]), ENTERPRISES);
        }
        for (c, &a) in acc.dividend.iter().enumerate() {
            set(a, c, ENTERPRISES);
        }
        for (c, (&r, &g)) in acc.rebate.iter().zip(&acc.government).enumerate() {
            set(r, c, GOVERNMENT);
            set(g, c, GOVERNMENT);
        }
        for (c, &a) in w.banks.iter().flat_map(|b| &b.account).enumerate() {
            set(a, c, BANKS);
        }
        for (c, &a) in w.fiscal.iter().flat_map(|g| &g.debt_holders).enumerate() {
            set(a, c, HOUSEHOLDS);
        }
        let n_states = inp.n_countries();
        let (currency, of_state, mints, reserve, numeraire) = match &w.currencies {
            Some(cur) => (
                cur.of_account.clone(),
                cur.of_country.clone(),
                cur.mint.clone(),
                cur.reserve.clone(),
                cur.numeraire,
            ),
            None => (vec![0; n], vec![0; n_states], vec![acc.mint], Vec::new(), 0),
        };
        assert_eq!(
            currency.len(),
            n,
            "an account opened after the currency layer"
        );
        for &m in &mints {
            sector[m.0 as usize] = CENTRAL_BANK as u8;
        }
        let mut members = vec![Vec::new(); mints.len()];
        for (c, &k) in of_state.iter().enumerate() {
            members[k as usize].push(c as u32);
        }
        Self {
            home,
            sector,
            currency,
            of_state,
            members,
            reserve,
            numeraire,
        }
    }

    /// Every state's official reserves row: its currency's reserve account, numeraire money,
    /// valued in the state's currency at rate `e` (numeraire per unit), held by its central bank
    /// against the rest of the world. The numeraire's own states hold none.
    fn reserves(&self, ledger: &Ledger, e: &[f64]) -> Vec<[i128; N_SECTOR]> {
        self.of_state
            .iter()
            .map(|&k| {
                let mut row = [0i128; N_SECTOR];
                if let Some(&a) = self.reserve.get(k as usize) {
                    let held = ledger.money_wide(a);
                    if k == self.numeraire {
                        assert_eq!(held, 0, "the numeraire holds reserves of its own");
                    } else {
                        let v = (held as f64 / e[k as usize]).round() as i128;
                        row[CENTRAL_BANK] = v;
                        row[ROW] = -v;
                    }
                }
                row
            })
            .collect()
    }

    /// Sector of account `a` in state `c`'s matrices, which hold only `c`'s currency.
    fn in_state(&self, c: u32, a: usize) -> usize {
        debug_assert_eq!(self.currency[a], self.of_state[c as usize]);
        if self.home[a] == c || self.sector[a] == CENTRAL_BANK as u8 {
            usize::from(self.sector[a])
        } else {
            ROW
        }
    }

    /// Every state's currency row: its own accounts by sector, its currency's mint as the
    /// central bank and every other account of the currency as the rest of the world.
    fn sheets(&self, ledger: &Ledger) -> Vec<[i128; N_SECTOR]> {
        let n_currency = self.members.len();
        let mut own = vec![[0i128; N_SECTOR]; self.of_state.len()];
        let (mut issued, mut total) = (vec![0i128; n_currency], vec![0i128; n_currency]);
        for a in 0..self.home.len() {
            let held = ledger.money_wide(AccountId(a as u32));
            let k = self.currency[a] as usize;
            total[k] += held;
            match self.home[a] {
                WORLD if self.sector[a] == CENTRAL_BANK as u8 => issued[k] += held,
                WORLD => {}
                c => own[c as usize][usize::from(self.sector[a])] += held,
            }
        }
        own.iter()
            .zip(&self.of_state)
            .map(|(own, &k)| {
                let k = k as usize;
                let mut row = *own;
                row[CENTRAL_BANK] = issued[k];
                row[ROW] = total[k] - issued[k] - own.iter().sum::<i128>();
                row
            })
            .collect()
    }
}

/// One state's matrices over one tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickMatrices {
    /// Balance sheets at the start of the tick.
    pub before: BalanceSheets,
    /// Balance sheets at the end of the tick.
    pub after: BalanceSheets,
    /// The tick's flows by row and sector.
    pub flows: Transactions,
    /// Financial assets each sector acquired in the tick, by instrument.
    pub acquired: [[i128; N_SECTOR]; N_INSTRUMENT],
    /// Holding gains and losses and other changes in volume of the tick, by instrument:
    /// reserves revalued at the new exchange rate, and the rounding of their minor units; the
    /// currency row's changes at a `money_scale` edit (ADR 0909); every other position is at par.
    pub revalued: [[i128; N_SECTOR]; N_INSTRUMENT],
}

impl TickMatrices {
    /// Flow and instrument rows sum to zero, each sector's net lending equals the financial
    /// assets it acquired, and the sheets move by exactly those acquisitions and revaluations.
    pub fn closes(&self) -> bool {
        self.before.rows_close()
            && self
                .revalued
                .iter()
                .all(|row| row.iter().sum::<i128>() == 0)
            && closes(
                &self.before,
                &self.after,
                &self.flows,
                &self.acquired,
                &self.revalued,
            )
    }
}

/// The sector matrices of every state, derived from the ledger and its journal (RFC 0453,
/// ADR 0626). It holds last tick's sheets and the reserve leg of the issues of money since it
/// started, which the ledger does not hold; nothing in it is state.
#[derive(Clone, Debug)]
pub struct LedgerView {
    sectors: Sectors,
    sheets: Vec<BalanceSheets>,
    /// Per state: the reserve leg of every [`MINT`] since the view started.
    issued: Vec<[i128; N_SECTOR]>,
    /// Per state: its reserve account's row at the end of last tick.
    held: Vec<[i128; N_SECTOR]>,
}

/// The exchange rates of `w`, or none with the currency layer off.
fn rates(w: &EconWorld) -> &[f64] {
    w.currencies.as_ref().map_or(&[], |c| &c.e)
}

/// The loans and deposits rows of state `c`: its enterprises' term loans and the households'
/// deposits that fund them, zero with banks off. What a run took out of a bank (RFC 0608) households hold on the central bank,
/// which lends it to the bank. A government owes the IMF abroad (RFC 0659), in its own money at the rate of the day.
fn term_book(w: &EconWorld, c: usize) -> [[i128; N_SECTOR]; 2] {
    let mut rows = [[0i128; N_SECTOR]; 2];
    if let Some(book) = w.banks.as_ref().and_then(|b| b.books[c].as_ref()) {
        let loans: i128 = book.loans.iter().sum();
        let homes: i128 = book.mortgages.iter().sum();
        let deposits: i128 = book.deposits.iter().sum();
        let run: i128 = book.withdrawn.iter().sum();
        [rows[0][BANKS], rows[0][ENTERPRISES]] = [loans + homes - run, -loans];
        rows[0][HOUSEHOLDS] = -homes;
        [rows[1][HOUSEHOLDS], rows[1][BANKS]] = [deposits, run - deposits];
        (rows[0][CENTRAL_BANK], rows[1][CENTRAL_BANK]) = (run, -run);
    }
    if let (Some(g), Some(cur)) = (&w.fiscal, &w.currencies)
        && let Some(loan) = g.fund.get(c)
    {
        let owed = (loan.owed as f64 / cur.e[cur.of_country[c] as usize]).round() as i128;
        rows[0][ROW] += owed;
        rows[0][GOVERNMENT] -= owed;
    }
    rows
}

impl LedgerView {
    /// The view of `w` as it stands, between ticks.
    pub fn new(w: &EconWorld) -> Self {
        let sectors = Sectors::of(w);
        let held = sectors.reserves(&w.ledger, rates(w));
        let issued = vec![[0i128; N_SECTOR]; held.len()];
        let mut sheets = Self::currency_sheets(&sectors, &w.ledger);
        for ((c, b), h) in sheets.iter_mut().enumerate().zip(&held) {
            b.positions[FX_RESERVES] = *h;
            [b.positions[LOANS], b.positions[DEPOSITS]] = term_book(w, c);
        }
        Self {
            sectors,
            sheets,
            issued,
            held,
        }
    }

    /// Last tick's sheets of every state.
    pub fn sheets(&self) -> &[BalanceSheets] {
        &self.sheets
    }

    /// State `c`'s agent-level claims in its currency: each account's money held on the
    /// currency's mint, a negative balance a liability to it, by the account's sector in `c`.
    pub fn claims(&self, ledger: &Ledger, c: usize) -> Vec<Claim> {
        let s = &self.sectors;
        let k = s.of_state[c];
        (0..s.home.len())
            .filter(|&a| s.currency[a] == k && s.sector[a] != CENTRAL_BANK as u8)
            .map(|a| Claim {
                instrument: CURRENCY,
                holder: s.in_state(c as u32, a),
                issuer: CENTRAL_BANK,
                amount: ledger.money_wide(AccountId(a as u32)),
            })
            .collect()
    }

    fn currency_sheets(sectors: &Sectors, ledger: &Ledger) -> Vec<BalanceSheets> {
        sectors
            .sheets(ledger)
            .into_iter()
            .map(|row| {
                let mut b = BalanceSheets::default();
                b.positions[CURRENCY] = row;
                b
            })
            .collect()
    }

    /// Every state's matrices over the tick `w` has just run, read from its journal, or `None`
    /// when accounts opened in it (a section switched on): the view then starts again from `w`.
    pub fn tick(&mut self, w: &EconWorld) -> Option<Vec<TickMatrices>> {
        let sectors = Sectors::of(w);
        if sectors != self.sectors {
            *self = Self::new(w);
            return None;
        }
        let s = &self.sectors;
        let n = self.sheets.len();
        let mut flows = vec![Transactions::default(); n];
        let mut acquired = vec![[[0i128; N_SECTOR]; N_INSTRUMENT]; n];
        let mut traded = vec![[0i128; N_SECTOR]; n];
        let mut scaled = vec![[0i128; N_SECTOR]; n];
        let mut touched = Vec::with_capacity(2);
        for e in w.ledger.journal().iter() {
            let (from, to) = (e.from.0 as usize, e.to.0 as usize);
            let k = s.currency[from];
            assert_eq!(k, s.currency[to], "a journal entry across currencies");
            touched.clear();
            touched.extend(
                [s.home[from], s.home[to]]
                    .into_iter()
                    .filter(|&c| c != WORLD),
            );
            let central = [from, to]
                .iter()
                .any(|&a| s.sector[a] == CENTRAL_BANK as u8);
            if central {
                touched.extend(s.members[k as usize].iter().copied());
            }
            if e.flow == RESERVES {
                // the reserve leg moves numeraire money between world accounts; the currency
                // leg is the central bank's, and reserves are never issued inside a tick
                assert!(
                    touched.is_empty() || (central && k != s.numeraire),
                    "reserves moved by a state's own account or issued inside a tick"
                );
            }
            touched.sort_unstable();
            touched.dedup();
            let amount = i128::from(e.amount);
            for &c in &touched {
                let (p, q) = (s.in_state(c, from), s.in_state(c, to));
                let acq = &mut acquired[c as usize];
                acq[CURRENCY][p] -= amount;
                acq[CURRENCY][q] += amount;
                match row(e.flow) {
                    Some(r) => flows[c as usize].post(r, p, q, amount),
                    // an other change in volume (ADR 0909): no transaction, so not acquired
                    None if e.flow == MONEY_SCALE => {
                        acq[CURRENCY][p] += amount;
                        acq[CURRENCY][q] -= amount;
                        let other = &mut scaled[c as usize];
                        other[p] -= amount;
                        other[q] += amount;
                    }
                    // the payer takes the claim, or cancels its own debt
                    None if e.flow == LOAN || e.flow == DEPOSIT => {
                        let claim = if e.flow == LOAN { LOANS } else { DEPOSITS };
                        acq[claim][p] += amount;
                        acq[claim][q] -= amount;
                    }
                    // the payer of money takes reserves of the same value, issued (MINT) or
                    // from the central bank's reserve account (RESERVES)
                    None => {
                        acq[FX_RESERVES][p] += amount;
                        acq[FX_RESERVES][q] -= amount;
                        let leg = if e.flow == MINT {
                            &mut self.issued[c as usize]
                        } else {
                            &mut traded[c as usize]
                        };
                        leg[p] += amount;
                        leg[q] -= amount;
                    }
                }
            }
        }
        let after = Self::currency_sheets(s, &w.ledger);
        let held = s.reserves(&w.ledger, rates(w));
        let out = (0..n)
            .map(|c| {
                let mut after = after[c];
                let mut revalued = [[0i128; N_SECTOR]; N_INSTRUMENT];
                for x in 0..N_SECTOR {
                    after.positions[FX_RESERVES][x] = self.issued[c][x] + held[c][x];
                    revalued[FX_RESERVES][x] = held[c][x] - self.held[c][x] - traded[c][x];
                    revalued[CURRENCY][x] = scaled[c][x];
                }
                // what lending does not explain in the term book is the unit it is counted in
                for (row, book) in [LOANS, DEPOSITS].into_iter().zip(term_book(w, c)) {
                    let before = &self.sheets[c].positions[row];
                    revalued[row] =
                        std::array::from_fn(|x| book[x] - before[x] - acquired[c][row][x]);
                    after.positions[row] = book;
                }
                TickMatrices {
                    before: self.sheets[c],
                    after,
                    flows: flows[c],
                    acquired: acquired[c],
                    revalued,
                }
            })
            .collect::<Vec<_>>();
        self.sheets = out.iter().map(|m| m.after).collect();
        self.held = held;
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(s: &mut u64) -> u64 {
        *s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *s >> 33
    }

    /// Random agent claims over 40 agents mapped onto sectors.
    fn claims(seed: u64, n: usize) -> Vec<Claim> {
        let mut s = seed;
        (0..n)
            .map(|_| Claim {
                instrument: lcg(&mut s) as usize % N_INSTRUMENT,
                holder: lcg(&mut s) as usize % N_SECTOR,
                issuer: lcg(&mut s) as usize % N_SECTOR,
                amount: (lcg(&mut s) % 1_000_000) as i128 * 1_000_000_000_000,
            })
            .collect()
    }

    #[test]
    fn agent_claims_aggregate_to_sector_matrices_exactly() {
        let cs = claims(7, 500);
        let b = BalanceSheets::from_claims(&cs);
        assert!(b.rows_close());
        for i in 0..N_INSTRUMENT {
            for s in 0..N_SECTOR {
                let assets: i128 = cs
                    .iter()
                    .filter(|c| c.instrument == i && c.holder == s)
                    .map(|c| c.amount)
                    .sum();
                let liabs: i128 = cs
                    .iter()
                    .filter(|c| c.instrument == i && c.issuer == s)
                    .map(|c| c.amount)
                    .sum();
                assert_eq!(b.positions[i][s], assets - liabs);
            }
        }
        let rev: Vec<Claim> = cs.iter().rev().copied().collect();
        assert_eq!(BalanceSheets::from_claims(&rev), b);
    }

    #[test]
    fn matrices_sum_to_zero_across_rows_and_columns_every_tick() {
        let mut b = BalanceSheets::from_claims(&claims(3, 200));
        let mut s = 11u64;
        for _ in 0..100 {
            let before = b;
            let mut tx = Transactions::default();
            let mut acquired = [[0i128; N_SECTOR]; N_INSTRUMENT];
            for _ in 0..20 {
                let f = lcg(&mut s) as usize % N_FLOW;
                let (p, q) = (
                    lcg(&mut s) as usize % N_SECTOR,
                    lcg(&mut s) as usize % N_SECTOR,
                );
                let a = (lcg(&mut s) % 10_000) as i128 * 1_000_000_000;
                tx.post(f, p, q, a);
                // Payment settles in deposits: payee gains, payer loses; banks are the counterparty.
                acquired[DEPOSITS][q] += a;
                acquired[DEPOSITS][p] -= a;
            }
            // Net-lending sectors lend to the rest: the deposit rows net to zero by construction.
            let mut reval = [[0i128; N_SECTOR]; N_INSTRUMENT];
            let r = (lcg(&mut s) % 1000) as i128;
            reval[BONDS][GOVERNMENT] = -r;
            reval[BONDS][CENTRAL_BANK] = r;
            let mut after = before;
            after.apply(&acquired, &reval);
            assert!(closes(&before, &after, &tx, &acquired, &reval));
            b = after;
        }
    }

    #[test]
    fn every_flow_the_ledger_posts_has_a_row() {
        for f in 1..=24u16 {
            let exchange =
                [MINT, RESERVES, MONEY_SCALE, LOAN, DEPOSIT, GOV_DEBT].contains(&Flow(f));
            assert_eq!(row(Flow(f)).is_none(), exchange, "flow {f}");
        }
        assert_eq!(row(EXPORT_TAX), Some(TAXES));
        assert_eq!(row(FINAL_DEMAND), Some(CONSUMPTION));
    }

    #[test]
    #[should_panic(expected = "flow 25 has no row")]
    fn an_unknown_flow_is_refused() {
        row(Flow(25));
    }

    #[test]
    fn a_leak_is_detected() {
        let mut tx = Transactions::default();
        tx.post(WAGES, ENTERPRISES, HOUSEHOLDS, 100);
        tx.flows[WAGES][HOUSEHOLDS] += 1;
        assert!(!tx.rows_close());
        let mut acquired = [[0i128; N_SECTOR]; N_INSTRUMENT];
        let mut ok = Transactions::default();
        ok.post(WAGES, ENTERPRISES, HOUSEHOLDS, 100);
        acquired[DEPOSITS][HOUSEHOLDS] = 100;
        acquired[DEPOSITS][ENTERPRISES] = -100;
        assert!(ok.columns_close(&acquired));
        acquired[DEPOSITS][BANKS] = 5;
        assert!(!ok.columns_close(&acquired));
    }
}
