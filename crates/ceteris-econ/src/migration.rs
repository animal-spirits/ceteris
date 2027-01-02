//! Internal migration logit (P4 Branch D1, ADR 0109, `specs/pop/SPEC.md`, Migration). A share
//! `mu_move` of each origin cell reconsiders; destinations are drawn by
//! `mu_od = exp((beta V_d - m_od)/nu) / sum_k exp((beta V_k - m_ok)/nu)`, with values `V` from one
//! Caliendo-Dvorkin-Parro Bellman update per tick. Flows are integers that carry their margins:
//! each origin's departures one carried total shared over its cells (RFC 0563, ADR 0937),
//! carried destination totals per choice-set entry and an unbiased controlled rounding of who
//! goes where on a Philox stream per (tick, origin) (RFC 0562, ADRs 0929 and 0930,
//! [`crate::rounding`]).
//! [`Migration`] is the state and tick step of system 227 (`EconWorld::with_migration`; off by
//! default). Choices are a sparse [`ChoiceSet`] per origin (itself, anchors, cheapest others up
//! to `K_d`). Flow utility is `ln wage`, or with `section.expected_wages` the log of what the wage buys times the chance of a job ([`crate::systems::expected_wages`], RFC 0726). Shortcut, tracked in #210: no settlement classes (D3).

use crate::admission::{Account, Carries, ration};
use crate::pop::{CELLS, Cohorts};
#[cfg(test)]
use crate::pop::{N_AGE, N_EDU};
use crate::rounding::{CARRY_LIMIT, Controlled, Split, Targets, spread_start};
use ceteris_core::entity::Kind;
use ceteris_core::rng::Stream;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

/// Log-sum-exp of `x`, stable against large magnitudes.
fn logsumexp(x: &[f64]) -> f64 {
    let max = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    max + libm::log(x.iter().map(|&v| libm::exp(v - max)).sum::<f64>())
}

/// Whether `x` is a share: finite and in [0, 1]. The monthly share `mu_move` that reconsiders
/// and the irregular share `z` of the rejected are shares (`specs/pop/SPEC.md`, Migration), and
/// so is settlement's `mu_move`: each sets a flow's expectation, and outside [0, 1] a carried
/// flow's carry would grow by about the excess every month without bound (#1747).
pub(crate) fn is_share(x: f64) -> bool {
    (0.0..=1.0).contains(&x)
}

/// Sparse choice set (`specs/pop/SPEC.md`, Bounds): per origin province the destinations it
/// considers and the moving costs to them, in CSR layout with ascending destination index.
/// The origin itself is always a member (staying).
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceSet {
    offsets: Vec<u32>,
    dest: Vec<u32>,
    cost: Vec<f64>,
}

impl ChoiceSet {
    /// The choice set of `rows`, one per origin: (destination, moving cost) in ascending
    /// destination order, the origin itself among them.
    pub fn from_rows(rows: Vec<Vec<(u32, f64)>>) -> Self {
        let mut offsets = vec![0u32];
        let (mut dest, mut cost) = (Vec::new(), Vec::new());
        for (o, row) in rows.into_iter().enumerate() {
            assert!(
                row.windows(2).all(|w| w[0].0 < w[1].0),
                "ascending destinations"
            );
            assert!(
                row.iter().any(|x| x.0 as usize == o),
                "the origin is a member"
            );
            for (d, c) in row {
                dest.push(d);
                cost.push(c);
            }
            offsets.push(dest.len() as u32);
        }
        Self {
            offsets,
            dest,
            cost,
        }
    }

    /// Per origin: itself, every `anchor` (largest cities, foreign gateways) and the cheapest
    /// remaining destinations (ties to the lowest index) up to `k` members, or all anchors if
    /// they already exceed `k`. `cost` is row-major `n x n`. `k >= n` keeps every destination.
    pub fn build(cost: &[f64], n: usize, k: usize, anchors: &[usize]) -> Self {
        assert_eq!(n * n, cost.len(), "square cost matrix");
        let mut offsets = vec![0u32];
        let (mut dest, mut kept) = (Vec::new(), Vec::new());
        for o in 0..n {
            let row = &cost[o * n..(o + 1) * n];
            let mut member = vec![false; n];
            member[o] = true;
            anchors.iter().for_each(|&a| member[a] = true);
            let mut rest: Vec<usize> = (0..n).filter(|&d| !member[d]).collect();
            rest.sort_by(|&i, &j| row[i].total_cmp(&row[j]).then(i.cmp(&j)));
            let have = member.iter().filter(|&&m| m).count();
            rest.iter()
                .take(k.saturating_sub(have))
                .for_each(|&d| member[d] = true);
            for d in (0..n).filter(|&d| member[d]) {
                dest.push(d as u32);
                kept.push(row[d]);
            }
            offsets.push(dest.len() as u32);
        }
        Self {
            offsets,
            dest,
            cost: kept,
        }
    }

    /// Every destination for every origin.
    pub fn dense(cost: &[f64], n: usize) -> Self {
        Self::build(cost, n, n, &[])
    }

    pub fn n(&self) -> usize {
        self.offsets.len() - 1
    }

    fn row(&self, o: usize) -> std::ops::Range<usize> {
        self.offsets[o] as usize..self.offsets[o + 1] as usize
    }

    /// Destination provinces considered from `o`, ascending.
    pub fn destinations(&self, o: usize) -> &[u32] {
        &self.dest[self.row(o)]
    }

    /// The position of the stay, `o` itself, in [`ChoiceSet::destinations`] of `o`.
    pub fn stay(&self, o: usize) -> usize {
        self.destinations(o)
            .iter()
            .position(|&d| d as usize == o)
            .expect("the origin is a member of its own choice set")
    }

    /// Choice-set entries other than the stay, over every origin: the layout of the carries
    /// per entry (ADRs 0929, 0931).
    pub fn n_others(&self) -> usize {
        self.dest.len() - self.n()
    }

    /// The entries of origin `o` other than the stay, in [`ChoiceSet::destinations`] order.
    pub fn others(&self, o: usize) -> std::ops::Range<usize> {
        let r = self.row(o);
        r.start - o..r.end - o - 1
    }

    /// The destinations of origin `o` other than itself, ascending, aligned with
    /// [`ChoiceSet::others`].
    pub fn others_dest(&self, o: usize) -> impl Iterator<Item = usize> + '_ {
        self.destinations(o)
            .iter()
            .map(|&d| d as usize)
            .filter(move |&d| d != o)
    }

    /// The destination of origin `o`'s entry `entry` ([`ChoiceSet::others`]).
    pub fn entry_destination(&self, o: usize, entry: usize) -> usize {
        let j = entry - self.others(o).start;
        let me = self.stay(o);
        self.destinations(o)[if j < me { j } else { j + 1 }] as usize
    }
}

/// Scaled utilities `(beta V_d - m_od)/nu` over the choice set of origin `o`.
fn scaled(v: &[f64], set: &ChoiceSet, o: usize, beta: f64, nu: f64) -> Vec<f64> {
    let r = set.row(o);
    set.dest[r.clone()]
        .iter()
        .zip(&set.cost[r])
        .map(|(&d, &m)| (beta * v[d as usize] - m) / nu)
        .collect()
}

/// Destination shares `mu_od` over the choice set of `o` (aligned with
/// [`ChoiceSet::destinations`]), summing to one.
pub fn shares(v: &[f64], set: &ChoiceSet, o: usize, beta: f64, nu: f64) -> Vec<f64> {
    let s = scaled(v, set, o, beta, nu);
    let lse = logsumexp(&s);
    s.iter().map(|&x| libm::exp(x - lse)).collect()
}

/// One value update: `V_o = u_o + nu ln sum_d exp((beta V_d - m_od)/nu)` over the choice set.
pub fn update_values(
    v: &[f64],
    flow_utility: &[f64],
    set: &ChoiceSet,
    beta: f64,
    nu: f64,
) -> Vec<f64> {
    (0..v.len())
        .map(|o| flow_utility[o] + nu * logsumexp(&scaled(v, set, o, beta, nu)))
        .collect()
}

/// RNG stream kind of system 227 (ADR 0930, `specs/pop/SPEC.md`, RNG): one stream per (tick,
/// origin province), entity the origin's index, drawn once per step of the controlled rounding
/// of the origin's (cell, destination) table and then of each of its binding entries'
/// admission tables, in choice-set order. `0x2271`: system 227's first stream kind.
pub const KIND: Kind = Kind(0x2271);

/// One move of a month: `persons` of `cell` from province `origin` to `destination`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    /// Origin province.
    pub origin: usize,
    /// Cohort cell, [`crate::pop::cell`] order.
    pub cell: usize,
    /// Destination province.
    pub destination: usize,
    /// Persons moved.
    pub persons: u64,
}

/// A month's moves of system 227 and each province's arrivals less departures, counted from
/// them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    /// Arrivals less departures per province.
    pub net: Vec<i64>,
    /// Every move made, domestic then admitted and irregular, each origin's in its walk order.
    pub moves: Vec<Move>,
}

/// What one origin's departures read: the values, the choice set and the parameters, the
/// pre-step counts and each province's country.
struct Origin<'a> {
    v: &'a [f64],
    choice: &'a ChoiceSet,
    beta: f64,
    nu: f64,
    mu_move: f64,
    pre: &'a [u64],
    country: &'a [usize],
}

/// One origin's departures: its domestic moves, its cross-border allocations `(entry, cell,
/// persons)` by entry then cell, and its stream after its table.
struct Departed {
    moves: Vec<Move>,
    foreign: Vec<(usize, usize, u64)>,
    stream: Stream,
}

/// Buffers of [`Origin::depart`], kept between origins.
#[derive(Default)]
struct Scratch {
    table: Controlled,
    /// Each cell's expected departures, the weights and targets of the origin's carried total
    /// over its cells, and its departures.
    expected: Vec<f64>,
    cells_split: Split,
    taken: Vec<u64>,
    rows: Vec<u64>,
    cells: Vec<usize>,
    /// The destination weights and the destination split's targets (#1745).
    weight: Vec<f64>,
    targets: Targets,
    total: Vec<u64>,
    out: Vec<u64>,
}

impl Origin<'_> {
    /// Origin `o`'s departures with its cells' departure carries and its entries' destination
    /// carries (ADRs 0937, 0929 and 0930), drawn on `stream`. It reads only its own state and
    /// stream, so the origins may run in any order.
    fn depart(
        &self,
        o: usize,
        departure: &mut [f64],
        destination: &mut [f64],
        mut stream: Stream,
        s: &mut Scratch,
    ) -> Departed {
        let (mut moves, mut foreign) = (Vec::new(), Vec::new());
        let share = shares(self.v, self.choice, o, self.beta, self.nu);
        let dest = self.choice.destinations(o);
        let me = self.choice.stay(o);
        let leave = 1.0 - share[me];
        if leave <= 0.0 {
            // Nobody's share leaves, so the exact flow is zero and no destination has a
            // weight: no departures, and every carry is kept. A carry at its bound must not
            // round to a departure with nowhere to go.
            return Departed {
                moves,
                foreign,
                stream,
            };
        }
        // ADR 0937: the origin's departures, one carried total over its cells, each expecting
        // mu N (1 - s_oo) on the pre-tick counts and capped at its count; a cell with nobody
        // expects none and keeps its carry
        let stocks = &self.pre[o * CELLS..(o + 1) * CELLS];
        s.expected.clear();
        s.expected
            .extend(stocks.iter().map(|&n| self.mu_move * n as f64 * leave));
        s.taken.clear();
        s.taken.resize(CELLS, 0);
        let (u, exact) = crate::rounding::carried_total(
            &s.expected,
            Some(stocks),
            departure,
            &mut s.cells_split,
            &mut s.taken,
        );
        let (rows, cells) = (&mut s.rows, &mut s.cells);
        rows.clear();
        cells.clear();
        for (c, &r) in s.taken.iter().enumerate() {
            if r > 0 {
                rows.push(r);
                cells.push(c);
            }
        }
        // ADR 0929: the destination totals, carried against the exact flow
        let entries = self.choice.others(o);
        let k = entries.len();
        s.weight.clear();
        s.weight.extend(
            (0..dest.len())
                .filter(|&j| j != me)
                .map(|j| share[j] / leave),
        );
        s.total.clear();
        s.total.resize(k, 0);
        crate::rounding::carried_split_with(
            u,
            exact,
            &s.weight,
            None,
            destination,
            &mut s.total,
            &mut s.targets,
        );
        if u > 0 {
            // ADR 0930: which cell's persons go to which destination
            let out = &mut s.out;
            out.clear();
            out.resize(rows.len() * k, 0);
            s.table.round(rows, &s.total, out, |a, b| {
                crate::rounding::below(&mut stream, a + b) < b
            });
            for (j, d) in self.choice.others_dest(o).enumerate() {
                for (i, &c) in cells.iter().enumerate() {
                    let persons = out[i * k + j];
                    if persons == 0 {
                        continue;
                    }
                    if self.country[d] == self.country[o] {
                        moves.push(Move {
                            origin: o,
                            cell: c,
                            destination: d,
                            persons,
                        });
                    } else {
                        foreign.push((entries.start + j, c, persons));
                    }
                }
            }
        }
        Departed {
            moves,
            foreign,
            stream,
        }
    }
}

/// P17 once a country has a cap: Beine, Docquier and Ozden's (2015) 0.247 for the part of a diaspora's pull that the rules of
/// admission make, United States, 1990 to 2000 (ADR 1323).
pub const DIASPORA: f64 = 0.25;

/// P170 once a country has a cap: the middle of the range of ADR 0109, 0 to 0.2 (ADR 1323).
pub const IRREGULAR: f64 = 0.1;

/// The flow utility of a province with pay `w`.
fn ln_pay(w: f64) -> f64 {
    libm::log(w.max(1e-12))
}

/// Migration state and parameters: costs, values, the per-country admission accounts and the
/// rounding carries of RFCs 0562 and 0563 (ADRs 0933 and 0938: `f64`, zero at the start of a
/// run, in the snapshot).
#[derive(Clone, Debug, PartialEq)]
pub struct Migration {
    /// Destinations considered by each origin and the moving costs to them.
    pub choice: ChoiceSet,
    pub beta: f64,
    pub nu: f64,
    /// Monthly share of each cell that reconsiders.
    pub mu_move: f64,
    /// Elasticity of the chance to be let in to the persons of one's country there (P17, ADR 1323).
    pub chi: f64,
    /// Share of rejected applicants who migrate irregularly.
    pub z: f64,
    /// Whether people go by what they expect to buy with their pay, and not by the wage (`section.expected_wages`, ADR 1324).
    pub expected: bool,
    /// Values `V` per province, carried between ticks.
    pub v: Vec<f64>,
    /// Admission cap and admissions this year, per destination country.
    pub accounts: Vec<Account>,
    /// Persons of origin country `i` settled in country `j` by migration, `i * n_countries + j`.
    pub diaspora: Vec<u64>,
    /// Departure carry per (origin province, cell), [`CELLS`] per province in the cohorts'
    /// layout: the cell's exact cumulative departures less its integer cumulative departures,
    /// not clamped; each origin's sum is its total's carry, not stored, within [-0.5, 0.5]
    /// while its expected departures never exceeded its persons (ADRs 0937, 0938).
    pub departure: Vec<f64>,
    /// Destination carry per choice-set entry other than the stay ([`ChoiceSet::others`]): the
    /// entry's exact cumulative flow less its integer cumulative flow (ADR 0929).
    pub destination: Vec<f64>,
    /// Admission carry per entry, as [`Migration::destination`]: its exact rationed admissions
    /// less its integer ones over the months its country's room bound (ADR 0931).
    pub admitted: Vec<f64>,
    /// Irregular carry per entry, as [`Migration::destination`]: its exact irregular migrants
    /// less its integer ones (ADR 0931).
    pub irregular: Vec<f64>,
    /// Irregular-total carry per destination country, in [-0.5, 0.5] (ADR 0931).
    pub irregular_total: Vec<f64>,
}

impl Migration {
    /// Migration on `choice`: values, carries and diaspora zero, every country uncapped, `chi`
    /// and `z` zero. A run then starts its departure carries ([`Migration::spread_carries`]). Halts on a `mu_move` that is not a share
    /// in [0, 1] (#1747).
    pub fn new(choice: ChoiceSet, n_countries: usize, beta: f64, nu: f64, mu_move: f64) -> Self {
        assert!(
            is_share(mu_move),
            "migration mu_move {mu_move} is not a share in [0, 1]"
        );
        let n = choice.n();
        let entries = choice.n_others();
        Self {
            choice,
            beta,
            nu,
            mu_move,
            chi: 0.0,
            z: 0.0,
            expected: false,
            v: vec![0.0; n],
            accounts: vec![Account::uncapped(); n_countries],
            diaspora: vec![0; n_countries * n_countries],
            departure: vec![0.0; n * CELLS],
            destination: vec![0.0; entries],
            admitted: vec![0.0; entries],
            irregular: vec![0.0; entries],
            irregular_total: vec![0.0; n_countries],
        }
    }

    /// Caps the admissions of country `c` at `cap` persons a year from `tick` on. The first cap of a run starts the diaspora's
    /// weight and the irregular share at [`DIASPORA`] and [`IRREGULAR`], which act under a cap alone (ADR 1323).
    pub fn cap(&mut self, c: usize, cap: u64, tick: u32) {
        if !self.capped() {
            (self.chi, self.z) = (DIASPORA, IRREGULAR);
        }
        self.accounts[c] = Account::from_month(cap, u64::from(tick));
    }

    /// Whether some country has had a cap.
    pub fn capped(&self) -> bool {
        self.accounts.iter().any(|a| a.cap != u64::MAX)
    }

    /// Multiplies the odds of moving, against staying, by `factor` between every two provinces of which `between` holds (ADR 1322),
    /// and returns how many pairs that are. The cost of a move is `-nu ln` of its odds at given values.
    pub fn ease(&mut self, factor: f64, between: impl Fn(usize, usize) -> bool) -> usize {
        let less = self.nu * libm::log(factor);
        let mut eased = 0;
        for o in 0..self.choice.n() {
            for k in self.choice.row(o) {
                let d = self.choice.dest[k] as usize;
                if d != o && between(o, d) {
                    self.choice.cost[k] -= less;
                    eased += 1;
                }
            }
        }
        eased
    }

    /// Has people go by `pay` in each province where they went by `was`, every move as likely as before (ADR 1324): what differs between
    /// the two goes into the values for good, and into the costs between them.
    pub fn go_by(&mut self, was: &[f64], pay: &[f64]) {
        let more: Vec<f64> = (was.iter().zip(pay))
            .map(|(&a, &b)| (ln_pay(b) - ln_pay(a)) / (1.0 - self.beta))
            .collect();
        for o in 0..self.choice.n() {
            for k in self.choice.row(o) {
                let d = self.choice.dest[k] as usize;
                self.choice.cost[k] += self.beta * (more[d] - more[o]);
            }
        }
        (self.v.iter_mut().zip(&more)).for_each(|(v, x)| *v += x);
    }

    /// Starts the departure carries of a run on `cohorts` spread over each origin province's
    /// cells that hold someone, their sum zero (ADR 0956, [`spread_start`]).
    pub fn spread_carries(&mut self, cohorts: &Cohorts) {
        for (p, n) in cohorts.counts().as_chunks::<CELLS>().0.iter().enumerate() {
            let at: Vec<usize> = (0..CELLS)
                .filter(|&k| n[k] > 0)
                .map(|k| p * CELLS + k)
                .collect();
            spread_start(&at, p, &mut self.departure);
        }
    }

    /// The first of the shares `mu_move` and `z` that is not one, named, with its value
    /// (#1747).
    fn not_a_share(&self) -> Option<String> {
        [("mu_move", self.mu_move), ("z", self.z)]
            .into_iter()
            .find(|&(_, x)| !is_share(x))
            .map(|(name, x)| format!("migration {name} {x} is not a share in [0, 1]"))
    }

    /// One monthly step (`specs/pop/SPEC.md`, Migration and System order): updates `V` from
    /// `wage`, then from the pre-tick counts each origin departs one carried total shared over
    /// its cells (ADR 0937), the origin's departures are split into carried destination totals
    /// (ADR 0929), and which cell's persons go where is drawn by controlled rounding on the
    /// origin's stream `draws(origin)` (ADR 0930); cross-border applications are rationed by
    /// each destination country's room with carried totals and drawn back to the cells
    /// (ADR 0931), and the domestic, admitted and irregular movers move. Persons only change
    /// province: the total is conserved, no cell gives more than it holds. Halts, before it
    /// moves anyone, on a `mu_move` or `z` that is not a share in [0, 1] (#1747): both are
    /// public fields.
    pub fn step(
        &mut self,
        cohorts: &mut Cohorts,
        wage: &[f64],
        country: &[usize],
        tick: u32,
        draws: impl Fn(usize) -> Stream + Sync,
    ) -> Moves {
        if let Some(why) = self.not_a_share() {
            panic!("{why}");
        }
        let n = self.v.len();
        let nc = self.accounts.len();
        let month = u64::from(tick % 12);
        if month == 0 {
            self.accounts.iter_mut().for_each(Account::new_year);
        }
        let utility: Vec<f64> = wage.iter().map(|&w| ln_pay(w)).collect();
        self.v = update_values(&self.v, &utility, &self.choice, self.beta, self.nu);

        let pre = cohorts.counts();
        // ADR 0930: each origin departs on its own stream and carries, so the origins run in
        // parallel and are gathered in origin order
        assert_eq!(
            self.departure.len(),
            n * CELLS,
            "a departure carry per cell"
        );
        let mut carries = Vec::with_capacity(n);
        let mut rest = &mut self.destination[..];
        for o in 0..n {
            let (mine, tail) = rest.split_at_mut(self.choice.others(o).len());
            carries.push(mine);
            rest = tail;
        }
        let at = Origin {
            v: &self.v,
            choice: &self.choice,
            beta: self.beta,
            nu: self.nu,
            mu_move: self.mu_move,
            pre,
            country,
        };
        let departed: Vec<Departed> = self
            .departure
            .par_chunks_mut(CELLS)
            .zip(carries)
            .enumerate()
            .map_init(Scratch::default, |s, (o, (departure, destination))| {
                at.depart(o, departure, destination, draws(o), s)
            })
            .collect();
        let mut streams = Vec::with_capacity(n);
        let mut moves = Vec::new();
        // cross-border allocations awaiting their country's rationing: (origin, entry, cell,
        // persons), by origin, then entry, then cell
        let mut foreign: Vec<(usize, usize, usize, u64)> = Vec::new();
        let mut applied = vec![0u64; self.choice.n_others()];
        for (o, d) in departed.into_iter().enumerate() {
            moves.extend(d.moves);
            for (entry, cell, persons) in d.foreign {
                foreign.push((o, entry, cell, persons));
                applied[entry] += persons;
            }
            streams.push(d.stream);
        }
        let mut table = Controlled::default();
        let (mut rows, mut out) = (Vec::new(), Vec::new());

        // ADR 0931: each destination country rations the entries applying to it
        let mut applying: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nc];
        for o in 0..n {
            let base = self.choice.others(o).start;
            for (j, d) in self.choice.others_dest(o).enumerate() {
                if applied[base + j] > 0 && country[d] != country[o] {
                    applying[country[d]].push((base + j, o));
                }
            }
        }
        let mut verdict = vec![[0u64; 3]; self.choice.n_others()];
        for (dc, apps) in applying.iter().enumerate() {
            if apps.is_empty() {
                continue;
            }
            let a: Vec<u64> = apps.iter().map(|&(e, _)| applied[e]).collect();
            // the persons of each origin country who live there
            let stock: Vec<u64> = apps
                .iter()
                .map(|&(_, o)| self.diaspora[country[o] * nc + dc])
                .collect();
            let mut carry = Carries {
                admitted: apps.iter().map(|&(e, _)| self.admitted[e]).collect(),
                irregular: apps.iter().map(|&(e, _)| self.irregular[e]).collect(),
                total: self.irregular_total[dc],
            };
            let room = self.accounts[dc].room(month);
            let r = ration(&a, &stock, room, self.chi, self.z, &mut carry);
            self.accounts[dc].record(r.admitted.iter().sum());
            self.irregular_total[dc] = carry.total;
            for (i, &(e, _)) in apps.iter().enumerate() {
                self.admitted[e] = carry.admitted[i];
                self.irregular[e] = carry.irregular[i];
                verdict[e] = [r.admitted[i], r.irregular[i], r.stay[i]];
            }
        }
        // ADR 0931: within each entry, which cells' applicants are admitted, go irregularly or
        // stay, on the origin's stream after its own table
        let mut start = 0;
        while start < foreign.len() {
            let (o, entry, _, _) = foreign[start];
            let end = start
                + foreign[start..]
                    .iter()
                    .take_while(|f| f.0 == o && f.1 == entry)
                    .count();
            let run = &foreign[start..end];
            let d = self.choice.entry_destination(o, entry);
            let cols = verdict[entry];
            rows.clear();
            rows.extend(run.iter().map(|f| f.3));
            out.clear();
            out.resize(rows.len() * 3, 0);
            let stream = &mut streams[o];
            table.round(&rows, &cols, &mut out, |a, b| {
                crate::rounding::below(stream, a + b) < b
            });
            for (i, &(_, _, c, _)) in run.iter().enumerate() {
                let persons = out[i * 3] + out[i * 3 + 1];
                if persons > 0 {
                    moves.push(Move {
                        origin: o,
                        cell: c,
                        destination: d,
                        persons,
                    });
                }
            }
            self.diaspora[country[o] * nc + country[d]] += cols[0] + cols[1];
            start = end;
        }

        let mut next = pre.to_vec();
        let mut net = vec![0i64; n];
        for m in &moves {
            let persons = i64::try_from(m.persons).expect("movers fit i64");
            net[m.origin] -= persons;
            net[m.destination] += persons;
            let from = &mut next[m.origin * CELLS + m.cell];
            *from = from.checked_sub(m.persons).unwrap_or_else(|| {
                panic!(
                    "province {} cell {}: {} movers from {from}",
                    m.origin, m.cell, m.persons
                )
            });
            next[m.destination * CELLS + m.cell] += m.persons;
        }
        cohorts.replace_counts(next);
        Moves { net, moves }
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32s(&self.choice.offsets);
        e.u32s(&self.choice.dest);
        e.f64s(&self.choice.cost);
        let k = [self.beta, self.nu, self.mu_move, self.chi, self.z, 1.0];
        // the sixth number only where people go by expected pay, so other snapshots keep their bytes
        e.f64s(&k[..if self.expected { 6 } else { 5 }]);
        e.f64s(&self.v);
        let split = |x: u64| [x as u32, (x >> 32) as u32];
        e.u32s(
            &self
                .accounts
                .iter()
                .flat_map(|a| split(a.cap))
                .collect::<Vec<_>>(),
        );
        e.u32s(
            &self
                .accounts
                .iter()
                .flat_map(|a| split(a.used))
                .collect::<Vec<_>>(),
        );
        e.u32s(
            &self
                .diaspora
                .iter()
                .flat_map(|&x| split(x))
                .collect::<Vec<_>>(),
        );
        // ADR 0933: the carries, after the diaspora
        e.f64s(&self.departure);
        e.f64s(&self.destination);
        e.f64s(&self.admitted);
        e.f64s(&self.irregular);
        e.f64s(&self.irregular_total);
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        let (offsets, dest, cost) = (d.u32s()?, d.u32s()?, d.f64s()?);
        let k = d.f64s()?;
        let v = d.f64s()?;
        let join = |w: &[u32]| -> Vec<u64> {
            w.chunks(2)
                .map(|p| u64::from(p[0]) | u64::from(p[1]) << 32)
                .collect()
        };
        let (cap, used) = (join(&d.u32s()?), join(&d.u32s()?));
        let diaspora = join(&d.u32s()?);
        let n = v.len();
        let well_formed = offsets.len() == n + 1
            && offsets.windows(2).all(|w| w[0] < w[1])
            && offsets[n] as usize == dest.len()
            && dest.len() == cost.len()
            && dest.iter().all(|&x| (x as usize) < n)
            && (0..n).all(|o| {
                let row = &dest[offsets[o] as usize..offsets[o + 1] as usize];
                row.windows(2).all(|w| w[0] < w[1]) && row.contains(&(o as u32))
            });
        if !matches!(k.len(), 5 | 6) || !well_formed || cap.len() != used.len() {
            return Err(DecodeError("migration section does not fit".into()));
        }
        let entries = dest.len() - n;
        // ADR 0938: a departure carry is not clamped, so only a carry that is not finite, or a
        // column too large for the split's arithmetic (#1745), is refused
        let departure = carries(d, "departure", n * CELLS, None)?;
        let destination = carries(d, "destination", entries, None)?;
        let admitted = carries(d, "admission", entries, None)?;
        let irregular = carries(d, "irregular", entries, None)?;
        let irregular_total = carries(d, "irregular-total", cap.len(), Some(0.5))?;
        let m = Self {
            choice: ChoiceSet {
                offsets,
                dest,
                cost,
            },
            beta: k[0],
            nu: k[1],
            mu_move: k[2],
            chi: k[3],
            z: k[4],
            expected: k.len() == 6,
            v,
            accounts: cap
                .iter()
                .zip(&used)
                .map(|(&cap, &used)| Account { cap, used })
                .collect(),
            diaspora,
            departure,
            destination,
            admitted,
            irregular,
            irregular_total,
        };
        // #1747: a share outside [0, 1] would grow its flows' carries without bound
        match m.not_a_share() {
            Some(why) => Err(DecodeError(why)),
            None => Ok(m),
        }
    }
}

/// A carry column of `len` entries, each finite and, where `bound` is given, within it of zero
/// (ADRs 0933, 0938), their absolute values summing to at most [`CARRY_LIMIT`], so that every
/// group the step sums from it splits in finite arithmetic (#1745).
pub(crate) fn carries(
    d: &mut Decoder,
    what: &str,
    len: usize,
    bound: Option<f64>,
) -> Result<Vec<f64>, DecodeError> {
    let v = d.f64s()?;
    if v.len() != len {
        return Err(DecodeError(format!(
            "{what} carries: {} entries, want {len}",
            v.len()
        )));
    }
    let within = |x: f64| x.is_finite() && bound.is_none_or(|b| (-b..=b).contains(&x));
    if let Some(x) = v.iter().find(|&&x| !within(x)) {
        return Err(DecodeError(format!("{what} carry {x} is out of range")));
    }
    // in column order; the entries are finite, so a sum past `f64::MAX` is infinite, never NaN
    let size: f64 = v.iter().map(|x| x.abs()).sum();
    if size > CARRY_LIMIT {
        return Err(DecodeError(format!(
            "{what} carries sum to {size:e} in absolute value, beyond f64::MAX / 4"
        )));
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::entity::EntityId;
    use ceteris_core::rng::Seed;
    use ceteris_core::schedule::SystemId;
    use proptest::prelude::*;

    #[test]
    fn shares_sum_to_one_and_favour_high_value() {
        let v = [1.0, 2.0, 3.0];
        let set = ChoiceSet::dense(&[0.0; 9], 3);
        let s = shares(&v, &set, 0, 1.0, 1.0);
        assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(s[2] > s[1] && s[1] > s[0]);
    }

    #[test]
    fn value_update_is_a_contraction_for_beta_below_one() {
        let cost = ChoiceSet::dense(&[0.0, 0.5, 0.5, 0.0], 2);
        let u = [1.0, 2.0];
        let mut v = vec![0.0, 0.0];
        for _ in 0..400 {
            v = update_values(&v, &u, &cost, 0.9, 1.0);
        }
        let next = update_values(&v, &u, &cost, 0.9, 1.0);
        assert!(v.iter().zip(&next).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    #[test]
    fn sparse_set_keeps_self_anchors_and_the_cheapest() {
        let cost = [
            0.0, 3.0, 1.0, 2.0, //
            3.0, 0.0, 1.0, 2.0, //
            1.0, 1.0, 0.0, 5.0, //
            2.0, 2.0, 5.0, 0.0,
        ];
        let set = ChoiceSet::build(&cost, 4, 3, &[3]);
        assert_eq!(set.destinations(0), &[0, 2, 3]);
        assert_eq!(set.destinations(2), &[0, 2, 3]);
        assert_eq!(set.destinations(3), &[0, 1, 3]);
    }

    #[test]
    fn full_size_sparse_set_is_the_dense_logit() {
        let cost = [0.0, 0.4, 0.9, 0.4, 0.0, 0.2, 0.9, 0.2, 0.0];
        let v = [0.3, 1.1, -0.2];
        let dense = ChoiceSet::dense(&cost, 3);
        assert_eq!(ChoiceSet::build(&cost, 3, 99, &[]), dense);
        let s = shares(&v, &dense, 1, 0.9, 0.5);
        assert!((s.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    }

    /// The origin's stream under system 227's kind (ADR 0930), as the schedule hands it out.
    fn draws(tick: u32) -> impl Fn(usize) -> Stream {
        move |o| Seed(42).stream(tick, SystemId(227), KIND, EntityId(o as u32))
    }

    /// Two provinces of one country, `stock` persons in province 0's first cell, beta 0 and
    /// equal costs, so province 0 sends half its reconsidering persons away.
    fn pair(stock: u64, mu: f64, cost: f64) -> (Migration, Cohorts) {
        let mut c = Cohorts::new(2);
        c.set(0, 0, 0, 0, stock);
        let set = ChoiceSet::dense(&[0.0, cost, cost, 0.0], 2);
        (Migration::new(set, 1, 0.0, 0.7, mu), c)
    }

    /// With no share leaving, a carry at its bound of one half rounds to no departure: the
    /// exact flow is zero and there is no destination to weigh, so the carry is kept.
    #[test]
    fn a_carry_at_its_bound_departs_nobody_when_no_share_leaves() {
        let (mut m, mut c) = pair(10, 0.5, 1e9);
        m.departure[0] = 0.5;
        let before = c.clone();
        let moved = m.step(&mut c, &[1.0, 1.0], &[0, 0], 0, draws(0));
        assert_eq!(c.counts(), before.counts());
        assert!(moved.net.iter().all(|&n| n == 0));
        assert_eq!(m.departure[0], 0.5);
    }

    #[test]
    fn infinite_costs_off_the_diagonal_keep_everyone_home() {
        let (mut m, mut c) = pair(1000, 0.5, 1e9);
        let before = c.clone();
        for t in 0..24 {
            let moved = m.step(&mut c, &[1.0, 5.0], &[0, 0], t, draws(t));
            assert!(moved.moves.is_empty());
        }
        assert_eq!(c, before);
    }

    #[test]
    fn zero_mobility_moves_nobody() {
        let (mut m, mut c) = pair(1000, 0.0, 0.0);
        let moved = m.step(&mut c, &[1.0, 5.0], &[0, 0], 0, draws(0));
        assert!(moved.moves.is_empty() && moved.net == [0, 0]);
    }

    #[test]
    fn excluded_destinations_receive_nothing() {
        let cost = [0.0, 9.0, 1.0, 9.0, 0.0, 9.0, 1.0, 9.0, 0.0];
        let set = ChoiceSet::build(&cost, 3, 2, &[]);
        assert_eq!(set.destinations(0), &[0, 2]);
        assert_eq!(set.n_others(), 3);
        assert_eq!((set.others(0), set.others(2)), (0..1, 2..3));
        assert_eq!(set.entry_destination(0, 0), 2);
        let mut c = Cohorts::new(3);
        c.set(0, 0, 0, 0, 900);
        let mut m = Migration::new(set, 1, 1.0, 1.0, 1.0);
        let moved = m.step(&mut c, &[1.0, 1.0, 1.0], &[0, 0, 0], 0, draws(0));
        assert!(moved.moves.iter().all(|x| x.destination == 2));
        assert_eq!(c.get(1, 0, 0, 0), 0);
        assert_eq!(moved.net[0] + moved.net[2], 0);
        assert!(moved.net[2] > 0);
    }

    /// #911: departures asked beyond a cell's count cannot take more persons than it holds:
    /// they are capped at the count (ADR 0937). A share above one is refused (#1747), so the
    /// target is lifted by a decoded carry of 20 on the expected 5: its 25 exceed the 10
    /// persons, and the carry keeps the target less the integer flow, 15, unclamped (ADR
    /// 0938): the half-person bound holds only while the target never exceeds the cap.
    #[test]
    fn more_movers_than_persons_stay_within_the_cell() {
        let (mut m, mut c) = pair(10, 1.0, 0.0);
        m.departure[0] = 20.0;
        let mut m = Migration::decode(&mut Decoder::new(&bits(&m))).unwrap();
        let moved = m.step(&mut c, &[1.0, 1e6], &[0, 0], 1, draws(1));
        assert_eq!(moved.net, [-10, 10]);
        assert_eq!((c.get(0, 0, 0, 0), c.get(1, 0, 0, 0)), (0, 10));
        assert_eq!(origin_carry(&m, 0), 15.0);
        assert_eq!(origin_carry(&m, 1), 0.0);
    }

    /// Origin `o`'s departure total's carry: the sum of its cells' carries (ADR 0938).
    fn origin_carry(m: &Migration, o: usize) -> f64 {
        m.departure[o * CELLS..(o + 1) * CELLS].iter().sum()
    }

    /// Each origin's exact departures this month on the pre-step counts `pre`, from the
    /// kernel's own shares.
    fn expected_departures(m: &Migration, pre: &[u64]) -> Vec<f64> {
        (0..m.v.len())
            .map(|o| {
                let share = shares(&m.v, &m.choice, o, m.beta, m.nu);
                let leave = 1.0 - share[m.choice.stay(o)];
                pre[o * CELLS..(o + 1) * CELLS]
                    .iter()
                    .map(|&n| m.mu_move * n as f64 * leave)
                    .sum()
            })
            .collect()
    }

    /// Each origin's departures this month, from the moves.
    fn departed(moved: &Moves, n: usize) -> Vec<u64> {
        let mut out = vec![0u64; n];
        for x in &moved.moves {
            out[x.origin] += x.persons;
        }
        out
    }

    /// RFC 0563 D6 criterion 4 for departures (ADR 0937): six provinces of one person in each of
    /// their 176 cells, 1,056 cells each expecting 0.001 departures a month (mu 0.0012, leave
    /// share 5/6), refilled each month: from zero carries each origin's cumulative departures
    /// stay within one half of their cumulative expectation every month for 120 months, its
    /// carry the sum of its cells'. No cell expects one half in the run, so per-cell carries
    /// from zero (ADR 0928) sent nobody.
    #[test]
    fn a_province_of_small_cells_records_its_expected_departures() {
        let n = 6;
        let mut m = Migration::new(ChoiceSet::dense(&vec![0.0; n * n], n), 1, 0.0, 0.7, 0.0012);
        let (mut got, mut want) = (vec![0u64; n], vec![0.0f64; n]);
        let mut worst = 0.0f64;
        for t in 0..120u32 {
            let mut c = Cohorts::new(n);
            for p in 0..n {
                for a in 0..N_AGE {
                    for sex in 0..2 {
                        for e in 0..N_EDU {
                            c.set(p, a, sex, e, 1);
                        }
                    }
                }
            }
            let exact = expected_departures(&m, c.counts());
            assert!(exact.iter().all(|&e| (e - 0.176).abs() < 1e-12));
            let moved = m.step(&mut c, &[1.0; 6], &[0; 6], t, draws(t));
            let sent = departed(&moved, n);
            for o in 0..n {
                got[o] += sent[o];
                want[o] += exact[o];
                let gap = got[o] as f64 - want[o];
                worst = worst.max(gap.abs());
                assert!(
                    gap.abs() <= 0.5 + 1e-9,
                    "month {t} origin {o}: {} against {}",
                    got[o],
                    want[o]
                );
                assert!(
                    (origin_carry(&m, o) + gap).abs() < 1e-9,
                    "the carry is the gap"
                );
            }
        }
        // 0.12 expected per cell over the run, 21.12 per origin
        assert!(got.iter().all(|&g| g == 21), "{got:?}");
        println!(
            "six origins of 176 cells at 0.001: {got:?} against {want:.3?}; largest gap {worst:.4}"
        );
    }

    /// RFC 0563 D6 criterion 5, the departure emulation of its study (finding 6) through the
    /// kernel: four provinces of 176 cells, persons per cell exponential with mean 60 (drawn on
    /// a Philox stream, not the emulation's), mu_move 0.05 and a leave share of 0.002, refilled each month for 120 months. Each province's
    /// cumulative departures stay within one half of their exact flow every month, so the four
    /// within 2 persons. Per-cell carries from zero (ADR 0928) on the same cells are reported.
    #[test]
    fn four_provinces_at_a_leave_share_of_0_002_record_their_expected_departures() {
        let n = 4;
        let nu = 0.7;
        // three others at one cost: leave = 3x / (1 + 3x) = 0.002
        let x = 0.002 / (3.0 * 0.998);
        let cost: Vec<f64> = (0..n * n)
            .map(|i| {
                if i / n == i % n {
                    0.0
                } else {
                    -nu * libm::log(x)
                }
            })
            .collect();
        let mut m = Migration::new(ChoiceSet::dense(&cost, n), 1, 0.0, nu, 0.05);
        let mut r = Seed(1).stream(0, SystemId(227), Kind(0x1742), EntityId(0));
        let persons: Vec<u64> = (0..n * CELLS)
            .map(|_| {
                let u = (r.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
                crate::pop::persons(libm::floor(-60.0 * libm::log(1.0 - u)))
            })
            .collect();
        let fill = || {
            let mut c = Cohorts::new(n);
            c.replace_counts(persons.clone());
            c
        };
        let (mut got, mut want) = (vec![0u64; n], vec![0.0f64; n]);
        let mut cell = vec![0.0f64; n * CELLS];
        let mut per_cell = 0u64;
        for t in 0..120u32 {
            let mut c = fill();
            let exact = expected_departures(&m, c.counts());
            let leave: Vec<f64> = (0..n)
                .map(|o| 1.0 - shares(&m.v, &m.choice, o, m.beta, m.nu)[m.choice.stay(o)])
                .collect();
            let moved = m.step(&mut c, &[1.0; 4], &[0; 4], t, draws(t));
            let sent = departed(&moved, n);
            for o in 0..n {
                got[o] += sent[o];
                want[o] += exact[o];
                assert!(
                    (got[o] as f64 - want[o]).abs() <= 0.5 + 1e-9,
                    "month {t} origin {o}: {} against {}",
                    got[o],
                    want[o]
                );
                for i in o * CELLS..(o + 1) * CELLS {
                    if persons[i] > 0 {
                        let target = 0.05 * persons[i] as f64 * leave[o] + cell[i];
                        let k = crate::pop::carried(target, persons[i]);
                        cell[i] = (target - k as f64).clamp(-0.5, 0.5);
                        per_cell += k;
                    }
                }
            }
        }
        let (total, exact) = (got.iter().sum::<u64>(), want.iter().sum::<f64>());
        assert!(
            (total as f64 - exact).abs() <= 2.0,
            "{total} against {exact}"
        );
        println!(
            "four provinces at leave 0.002: {total} against {exact:.1} ({:+.3}%), by province \
             {got:?} against {want:.2?}; per-cell carries from zero {per_cell} ({:+.3}%)",
            100.0 * (total as f64 - exact) / exact,
            100.0 * (per_cell as f64 - exact) / exact
        );
    }

    /// ADR 0937: an origin of one cell expecting 0.3 departures a month, refilled each month,
    /// has 3 or 4 in each year, and its cumulative departures stay within one half of their
    /// expectation. `round(mu N)` with no carry sent nobody.
    #[test]
    fn a_cell_expecting_under_half_a_departure_a_month_records_its_expectation() {
        // stay share one half at equal costs: 30 persons at mu 0.02 expect 0.3 departures
        let (mut m, mut c) = pair(30, 0.02, 0.0);
        let (mut gone, mut year) = (0u64, 0u64);
        for t in 0..120u32 {
            c.set(0, 0, 0, 0, 30);
            c.set(1, 0, 0, 0, 0);
            let moved = m.step(&mut c, &[1.0, 1.0], &[0, 0], t, draws(t));
            let sent = u64::try_from(-moved.net[0]).unwrap();
            gone += sent;
            year += sent;
            let expected = 0.3 * f64::from(t + 1);
            assert!(
                (gone as f64 - expected).abs() <= 0.5 + 1e-9,
                "month {t}: {gone} against {expected}"
            );
            if t % 12 == 11 {
                assert!(year == 3 || year == 4, "year {}: {year}", t / 12);
                year = 0;
            }
        }
        assert_eq!(gone, 36);
    }

    /// The step is a function of the seed: two runs agree bit for bit, another seed draws
    /// another allocation with the same margins.
    #[test]
    fn the_draw_is_a_function_of_the_seed() {
        let cost = [0.0, 0.5, 0.6, 0.5, 0.0, 0.4, 0.6, 0.4, 0.0];
        let run = |seed: u64| {
            let mut c = Cohorts::new(3);
            for e in 0..N_EDU {
                c.set(0, 5, 1, e, 997 + e as u64);
                c.set(1, 6, 0, e, 401 * (e as u64 + 1));
            }
            let mut m = Migration::new(ChoiceSet::dense(&cost, 3), 1, 0.0, 0.7, 0.03);
            let mut log = Vec::new();
            for t in 0..12 {
                let moved = m.step(&mut c, &[1.0; 3], &[0; 3], t, |o| {
                    Seed(seed).stream(t, SystemId(227), KIND, EntityId(o as u32))
                });
                log.push(moved);
            }
            (c, m, log)
        };
        let (a, b, other) = (run(1), run(1), run(2));
        assert_eq!(a.0, b.0);
        assert_eq!(a.2, b.2);
        assert_eq!(bits(&a.1), bits(&b.1));
        // the first month's margins are the seed's to keep; who moved is not
        assert_eq!(a.2[0].net, other.2[0].net);
        assert_ne!(a.2, other.2);
    }

    fn bits(m: &Migration) -> Vec<u8> {
        let mut e = Encoder::default();
        m.encode(&mut e);
        e.into_bytes()
    }

    /// ADRs 0933 and 0938: the carries round-trip through the snapshot bit for bit, and a decode
    /// refuses a carry column of the wrong length, an irregular-total carry beyond one half and
    /// any carry that is not finite; a departure carry beyond one half decodes.
    #[test]
    fn the_migration_carries_survive_a_snapshot() {
        let cost = [0.0, 0.5, 1.0, 0.5, 0.0, 1.0, 1.0, 1.0, 0.0];
        let mut c = Cohorts::new(3);
        for a in 0..N_AGE {
            c.set(0, a, 0, 1, 37 + a as u64);
            c.set(2, a, 1, 2, 53);
        }
        let mut m = Migration::new(ChoiceSet::dense(&cost, 3), 2, 0.0, 0.7, 0.04);
        m.z = 0.2;
        m.accounts[1].cap = 12;
        for t in 0..14 {
            m.step(&mut c, &[1.0, 1.0, 2.0], &[0, 0, 1], t, draws(t));
        }
        assert!(m.departure.iter().any(|&k| k != 0.0));
        assert!(m.destination.iter().any(|&k| k != 0.0));
        assert!(m.admitted.iter().chain(&m.irregular).any(|&k| k != 0.0));
        let decode = |m: &Migration| {
            let bytes = bits(m);
            Migration::decode(&mut Decoder::new(&bytes))
        };
        let back = decode(&m).unwrap();
        assert_eq!(bits(&back), bits(&m));
        let refused = |m: Migration, why: &str| {
            let e = decode(&m).unwrap_err();
            assert!(e.0.contains(why), "{} lacks {why}", e.0);
        };
        // ADR 0938: a departure carry is not clamped, so one beyond one half decodes, and one
        // that is not finite is refused
        let mut wide = m.clone();
        wide.departure[3] = 0.75;
        assert_eq!(bits(&decode(&wide).unwrap()), bits(&wide));
        let mut nan = m.clone();
        nan.departure[5] = f64::NAN;
        refused(nan, "departure carry NaN");
        let mut inf = m.clone();
        inf.departure[2] = f64::NEG_INFINITY;
        refused(inf, "departure carry -inf");
        let mut wide = m.clone();
        wide.irregular_total[0] = -0.6;
        refused(wide, "irregular-total carry -0.6");
        let mut nan = m.clone();
        nan.destination[1] = f64::NAN;
        refused(nan, "destination carry NaN");
        let mut inf = m.clone();
        inf.admitted[0] = f64::INFINITY;
        refused(inf, "admission carry inf");
        let mut short = m.clone();
        short.irregular.pop();
        refused(short, "irregular carries");
        let mut far = m.clone();
        far.destination[0] = 40.0;
        assert_eq!(bits(&decode(&far).unwrap()), bits(&far));
    }

    /// #1745: a decode refuses a carry column whose absolute values sum beyond `f64::MAX / 4`
    /// (`rounding::CARRY_LIMIT`), so no origin's carried total or split can overflow: one
    /// departure carry of 1e308, two of 3e307 in one origin (each within the limit, and two
    /// of 1e308 would overflow the origin's sum), and the same for the destination, admission
    /// and irregular columns. A carry of 1e300 is within it and decodes bit for bit.
    #[test]
    fn a_carry_column_beyond_the_split_arithmetic_is_refused() {
        let cost = [0.0, 0.5, 1.0, 0.5, 0.0, 1.0, 1.0, 1.0, 0.0];
        let m = Migration::new(ChoiceSet::dense(&cost, 3), 2, 0.0, 0.7, 0.04);
        let decode = |m: &Migration| Migration::decode(&mut Decoder::new(&bits(m)));
        let refused = |m: Migration, why: &str| {
            let e = decode(&m).unwrap_err();
            assert!(e.0.contains(why), "{} lacks {why}", e.0);
        };
        let mut one = m.clone();
        one.departure[CELLS + 3] = 1e308;
        refused(one, "departure carries sum to 1e308");
        let mut two = m.clone();
        two.departure[CELLS + 3] = 3e307;
        two.departure[CELLS + 4] = -3e307;
        refused(two, "departure carries sum to 6e307");
        let mut over = m.clone();
        over.departure[0] = f64::MAX;
        over.departure[1] = f64::MAX;
        refused(over, "departure carries sum to inf");
        let mut dest = m.clone();
        dest.destination[0] = 1e308;
        refused(dest, "destination carries sum to");
        let mut adm = m.clone();
        adm.admitted[1] = -1e308;
        refused(adm, "admission carries sum to");
        let mut irr = m.clone();
        irr.irregular[2] = 1e308;
        refused(irr, "irregular carries sum to");
        let mut big = m.clone();
        big.departure[7] = 1e300;
        big.destination[1] = -1e300;
        assert_eq!(bits(&decode(&big).unwrap()), bits(&big));
    }

    /// #1745: a snapshot carrying 1e300 in an empty cell decodes (within the limit) and steps
    /// without halting: the cell's target, beyond `u64`, takes the origin's total before it is
    /// converted to persons, and its cap of nobody gives it none; the origin's total carry
    /// asks for every person it may, so its ten persons all depart, the world's total kept.
    #[test]
    fn a_huge_carry_in_an_empty_cell_steps_without_halting() {
        let (mut m, mut c) = pair(10, 0.5, 0.0);
        m.departure[1] = 1e300;
        let mut m = Migration::decode(&mut Decoder::new(&bits(&m))).unwrap();
        let moved = m.step(&mut c, &[1.0, 1.0], &[0, 0], 1, draws(1));
        assert_eq!(moved.net, [-10, 10]);
        assert_eq!((c.get(0, 0, 0, 0), c.get(1, 0, 0, 0)), (0, 10));
        assert_eq!(m.departure[1], 1e300, "the empty cell keeps its carry");
        assert!(
            m.departure
                .iter()
                .chain(&m.destination)
                .all(|k| k.is_finite())
        );
        // the next month the origin is empty and expects nothing, so it keeps its carries
        let kept = m.departure.clone();
        let moved = m.step(&mut c, &[1.0, 1.0], &[0, 0], 2, draws(2));
        assert_eq!(c.total(), 10);
        assert_eq!(moved.net.iter().sum::<i64>(), 0);
        assert_eq!(m.departure[..CELLS], kept[..CELLS]);
    }

    /// Shares outside [0, 1] or not finite (#1747): below zero, above one, the issue's 1e307
    /// and every non-finite value.
    const NOT_SHARES: [f64; 6] = [
        -1e-9,
        1.0 + 1e-9,
        1e307,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];

    /// #1747: `mu_move` is a monthly share (`specs/pop/SPEC.md`, Migration), so the
    /// constructor halts on each value outside [0, 1] or not finite, naming it, and takes
    /// both ends.
    #[test]
    fn a_reconsidering_share_outside_zero_to_one_is_refused() {
        let set = ChoiceSet::dense(&[0.0, 1.0, 1.0, 0.0], 2);
        for mu in NOT_SHARES {
            let got = std::panic::catch_unwind(|| Migration::new(set.clone(), 1, 0.0, 0.7, mu));
            let why = got.expect_err(&format!("mu_move {mu} accepted"));
            let why = why.downcast_ref::<String>().expect("a message");
            assert!(why.contains(&format!("mu_move {mu}")), "{why}");
        }
        for mu in [0.0, 1.0] {
            assert_eq!(Migration::new(set.clone(), 1, 0.0, 0.7, mu).mu_move, mu);
        }
    }

    /// #1747: a decode refuses `mu_move` and the irregular share `z` at each value outside
    /// [0, 1] or not finite, naming it, and decodes both ends bit for bit.
    #[test]
    fn a_snapshot_share_outside_zero_to_one_is_refused() {
        let cost = [0.0, 0.5, 1.0, 0.5, 0.0, 1.0, 1.0, 1.0, 0.0];
        let m = Migration::new(ChoiceSet::dense(&cost, 3), 2, 0.0, 0.7, 0.04);
        let decode = |m: &Migration| Migration::decode(&mut Decoder::new(&bits(m)));
        for x in NOT_SHARES {
            let mut mu = m.clone();
            mu.mu_move = x;
            let e = decode(&mu).expect_err(&format!("mu_move {x} decoded"));
            assert!(e.0.contains(&format!("mu_move {x}")), "{}", e.0);
            let mut z = m.clone();
            z.z = x;
            let e = decode(&z).expect_err(&format!("z {x} decoded"));
            assert!(e.0.contains(&format!("z {x}")), "{}", e.0);
        }
        for x in [0.0, 1.0] {
            let mut ends = m.clone();
            (ends.mu_move, ends.z) = (x, x);
            assert_eq!(bits(&decode(&ends).unwrap()), bits(&ends));
        }
    }

    /// #1747: the shares are public fields, so a step halts on `mu_move` or `z` outside [0, 1]
    /// or not finite set after construction, before it changes the cohorts or its own state
    /// (#1749).
    #[test]
    fn a_step_halts_on_a_share_outside_zero_to_one() {
        for x in NOT_SHARES {
            for field in ["mu_move", "z"] {
                let (mut m, mut c) = pair(10, 0.5, 0.0);
                match field {
                    "mu_move" => m.mu_move = x,
                    _ => m.z = x,
                }
                let before = (bits(&m), c.clone());
                let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    m.step(&mut c, &[1.0, 1.0], &[0, 0], 1, draws(1));
                }));
                assert_eq!((bits(&m), c), before, "{field} {x} changed the state");
                let why = got.expect_err(&format!("{field} {x} stepped"));
                let why = why.downcast_ref::<String>().expect("a message");
                assert!(why.contains(&format!("{field} {x}")), "{why}");
            }
        }
    }

    proptest! {
        /// Every origin's cells give at most what they hold and the world total is kept, at
        /// any reconsidering share and costs, and each origin's carry stays within one half.
        #[test]
        fn departures_never_exceed_the_cell(
            stock in proptest::collection::vec(0u64..50_000, 4),
            mu in 0.0f64..1.0,
            v in proptest::collection::vec(-5.0f64..5.0, 4),
            cost in proptest::collection::vec(0.0f64..5.0, 16),
        ) {
            let mut c = Cohorts::new(4);
            for (p, &n) in stock.iter().enumerate() {
                c.set(p, 4, p % 2, p % N_EDU, n);
            }
            let mut m = Migration::new(ChoiceSet::dense(&cost, 4), 2, 0.95, 0.7, mu);
            m.v = v;
            let total = c.total();
            for t in 0..3 {
                let moved = m.step(&mut c, &[1.0, 2.0, 1.5, 0.5], &[0, 0, 1, 1], t, draws(t));
                prop_assert_eq!(moved.net.iter().sum::<i64>(), 0);
                prop_assert_eq!(c.total(), total);
            }
            // ADR 0938: each origin's carry, its cells' sum, within one half, as its expected
            // departures never exceed its persons at a share below one
            for o in 0..4 {
                let r = origin_carry(&m, o);
                prop_assert!(r.abs() <= 0.5 + 1e-9, "origin {} carry {}", o, r);
            }
        }
    }
}
