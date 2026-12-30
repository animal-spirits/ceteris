//! Capital formation pipeline for one (cell, asset class) (P5 Branch D1, ADR 0204, DESIGN 7.4).
//! An order waits out the permit lag, then passes `k` Erlang stages of mean total time `T`:
//! `W[s](t+1) = W[s](t) + flow[s-1](t) - flow[s](t)`, `flow[s] = (k/T) W[s] fill`,
//! `K(t+1) = (1-delta) K(t) + flow[k-1](t)`. Each stage does `1/k` of the work, paid in goods
//! at the order's locked input mix. Orders enter the first stage the tick they leave the permit
//! queue, so `k = 1, T = 1, lag = 0` is the instant rule. Paused
//! work-in-progress depreciation, cash calls and write-offs wait on Branch F.
//! In the tick as system 234, off by default (`EconWorld::with_capital`, #534): one pipeline per
//! enterprise. The enterprise buys its pipeline's goods with its input orders at E3 and pays for
//! them from its own cash, so retained earnings finance investment (7.4); system 234 draws them
//! from its stocks, and progress is the covered share ([`fill`]). Pops keep their fixed
//! investment share of final demand unspent while capital is on: the saving that matches the
//! retained earnings. Production reads the capital: A scales by
//! `(K/K0)^(1-s_L)` (`Capital::factor`), K0 the stock at switch-on.

use std::collections::VecDeque;
use std::sync::Arc;

use ceteris_core::ledger::Draw;
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};
use rayon::prelude::*;

/// Opens the capital section of a snapshot, which follows the state cells one.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F04;

/// Enterprises whose pipelines one task moves on.
pub(crate) const BLOCK: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    pub size: f64,
    /// Goods per unit of capital, fixed when the order is placed.
    pub mix: Arc<[f64]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pipeline {
    k: usize,
    mean_time: f64,
    delta: f64,
    capital: f64,
    stages: Vec<f64>,
    /// Each stage's goods per unit of its work, one stage after another.
    stage_mix: Vec<f64>,
    permit: VecDeque<Option<Order>>,
}

impl Pipeline {
    pub fn new(
        k: usize,
        mean_time: f64,
        delta: f64,
        permit_lag: usize,
        capital: f64,
        goods: usize,
    ) -> Self {
        Self {
            k,
            mean_time,
            delta,
            capital,
            stages: vec![0.0; k],
            stage_mix: vec![0.0; goods * k],
            permit: (0..permit_lag).map(|_| None).collect(),
        }
    }

    /// The data state of ADR 0089: work in progress per stage is the fixed point of the step
    /// (the order joins stage 0 before it flows: `I/r` per later stage, `I(1-r)/r` in stage 0 with
    /// `r = k/T`), and capital replaces its own depreciation.
    pub fn steady_state(
        k: usize,
        mean_time: f64,
        delta: f64,
        permit_lag: usize,
        investment: f64,
        mix: &Arc<[f64]>,
    ) -> Self {
        let mut p = Self::new(
            k,
            mean_time,
            delta,
            permit_lag,
            investment / delta,
            mix.len(),
        );
        let r = k as f64 / mean_time;
        p.stages.fill(investment / r);
        p.stages[0] *= 1.0 - r;
        p.stage_mix = mix.repeat(k);
        p.permit = (0..permit_lag)
            .map(|_| {
                Some(Order {
                    size: investment,
                    mix: Arc::clone(mix),
                })
            })
            .collect();
        p
    }

    /// What one unit that joins the first stage this month stands for where orders grow by `g` a month: the units in each stage,
    /// those finished this month and the month's work.
    fn per_order(&self, g: f64) -> (Vec<f64>, f64, f64) {
        let (r, up) = (self.k as f64 / self.mean_time, libm::exp(g));
        let left = up - 1.0 + r;
        let mut stages = vec![(1.0 - r) / left; self.k];
        let mut flow = r * up / left;
        let mut work = r * (1.0 + stages[0]);
        for w in &mut stages[1..] {
            *w = flow / left;
            work += r * *w;
            flow = r * *w;
        }
        (stages, flow, work)
    }

    /// Has the pipeline of orders that always grew by `from` a month, 0 for a [`Pipeline::steady_state`], be that of orders
    /// that grow by `g`, with the work of this month what it was (RFC 0681): older orders are smaller, and capital keeps
    /// pace, `done / (delta + g)`. Returns this month's order over what it was.
    fn grow(&mut self, from: f64, g: f64) -> f64 {
        let up = libm::exp(g);
        let (stages, flow, work) = self.per_order(g);
        // this month's work, which is that of a steady state with as many finished a month as `was`
        let was = if from == 0.0 {
            self.capital * self.delta
        } else {
            let (_, flow, work) = self.per_order(from);
            self.capital * (libm::exp(from) - 1.0 + self.delta) / flow * work / self.k as f64
        };
        let joins = was * self.k as f64 / work;
        for (to, w) in self.stages.iter_mut().zip(stages) {
            *to = joins * w;
        }
        for (age, o) in self.permit.iter_mut().flatten().enumerate() {
            o.size = joins * libm::exp(g * age as f64);
        }
        self.capital = joins * flow / (up - 1.0 + self.delta);
        if was > 0.0 && from == 0.0 {
            joins * libm::exp(g * self.permit.len() as f64) / was
        } else if was > 0.0 {
            let (_, _, before) = self.per_order(from);
            before / work * libm::exp((g - from) * self.permit.len() as f64)
        } else {
            1.0
        }
    }

    fn encode(&self, e: &mut Encoder) {
        e.count(self.k);
        e.f64(self.mean_time);
        e.f64(self.delta);
        e.f64(self.capital);
        e.f64s(&self.stages);
        for m in self.mixes() {
            e.f64s(m);
        }
        e.count(self.permit.len());
        for o in &self.permit {
            match o {
                Some(o) => {
                    e.u8(1);
                    e.f64(o.size);
                    e.f64s(&o.mix);
                }
                None => e.u8(0),
            }
        }
    }

    fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        let k = d.count()?;
        let (mean_time, delta, capital) = (d.f64()?, d.f64()?, d.f64()?);
        let stages = d.f64s()?;
        if stages.len() != k || k == 0 {
            return Err(DecodeError("capital stages".into()));
        }
        let mixes = (0..k).map(|_| d.f64s()).collect::<Result<Vec<_>, _>>()?;
        if mixes.iter().any(|m| m.len() != mixes[0].len()) {
            return Err(DecodeError("capital stage mixes".into()));
        }
        let stage_mix = mixes.concat();
        let lag = d.count()?;
        let permit = (0..lag)
            .map(|_| match d.u8()? {
                0 => Ok(None),
                1 => Ok(Some(Order {
                    size: d.f64()?,
                    mix: d.f64s()?.into(),
                })),
                _ => Err(DecodeError("capital permit flag".into())),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            k,
            mean_time,
            delta,
            capital,
            stages,
            stage_mix,
            permit,
        })
    }

    fn goods(&self) -> usize {
        self.stage_mix.len() / self.k
    }

    fn mixes(&self) -> impl Iterator<Item = &[f64]> {
        let goods = self.goods();
        (0..self.k).map(move |s| &self.stage_mix[s * goods..(s + 1) * goods])
    }

    /// Depreciation a month.
    pub fn delta(&self) -> f64 {
        self.delta
    }

    pub fn capital(&self) -> f64 {
        self.capital
    }

    pub fn stage_wip(&self) -> &[f64] {
        &self.stages
    }

    /// Capital-equivalent work already done on units still in the pipeline.
    pub fn wip_value(&self) -> f64 {
        let k = self.k as f64;
        self.stages
            .iter()
            .enumerate()
            .map(|(s, w)| w * s as f64 / k)
            .sum()
    }

    #[cfg(test)]
    fn permit_size(&self) -> f64 {
        self.permit.iter().flatten().map(|o| o.size).sum()
    }

    /// Goods wanted this tick, per good, if every stage progressed in full.
    pub fn goods_demand(&self, out: &mut [f64]) {
        out.fill(0.0);
        for (w, mix) in self.stages.iter().zip(self.mixes()) {
            for (o, m) in out.iter_mut().zip(mix) {
                *o += m * w / self.mean_time;
            }
        }
    }

    /// Advances one period with delivered share `fill` in `[0, 1]` and the new order, if any.
    /// Returns the capital-equivalent work paid for this tick.
    pub fn step(&mut self, fill: f64, order: Option<Order>) -> f64 {
        self.admit(order);
        self.advance(fill)
    }

    /// Places this tick's order: it joins the permit queue, and the order leaving the queue (the
    /// new one itself without a permit lag) joins stage 0 at its locked mix.
    pub fn admit(&mut self, order: Option<Order>) {
        let arriving = if self.permit.is_empty() {
            order
        } else {
            self.permit.push_back(order);
            self.permit.pop_front().flatten()
        };
        if let Some(o) = arriving {
            self.join(o.size, &o.mix);
        }
    }

    /// An order of `size` units at `mix` joins stage 0.
    fn join(&mut self, size: f64, mix: &[f64]) {
        let w = &mut self.stages[0];
        for (m, n) in self.stage_mix.iter_mut().zip(mix) {
            *m = if *w + size > 0.0 {
                (*m * *w + n * size) / (*w + size)
            } else {
                0.0
            };
        }
        *w += size;
    }

    /// Moves the work in progress on at delivered share `fill` in `[0, 1]`, after [`Pipeline::admit`];
    /// returns the capital-equivalent work paid for this tick, which used `fill` times
    /// [`Pipeline::goods_demand`] of goods.
    pub fn advance(&mut self, fill: f64) -> f64 {
        let rate = self.k as f64 / self.mean_time * fill;
        let goods = self.goods();
        let paid = self.stages.iter().map(|w| rate * w).sum::<f64>() / self.k as f64;
        let mut done = 0.0;
        // the last stage first, so each passes on what it held at the start of the period
        for s in (0..self.k).rev() {
            let flow = rate * self.stages[s];
            self.stages[s] -= flow;
            if s + 1 == self.k {
                done = flow;
            } else if flow > 0.0 {
                let w = self.stages[s + 1];
                let total = w + flow;
                let (from, to) = self.stage_mix[s * goods..].split_at_mut(goods);
                for (to, from) in to.iter_mut().zip(from) {
                    *to = (*to * w + *from * flow) / total;
                }
                self.stages[s + 1] += flow;
            }
        }
        self.capital = (1.0 - self.delta) * self.capital + done;
        paid
    }
}

/// The share of a pipeline's goods demand `need` that the stocks `held` cover: the scarcest
/// good's held over needed, at most 1; 1 when nothing is needed (ADR 0204's
/// `min(1, delivered / ordered)` with a Leontief bundle).
pub fn fill(need: &[f64], held: impl Fn(usize) -> f64) -> f64 {
    need.iter()
        .enumerate()
        .filter(|(_, n)| **n > 0.0)
        .fold(1.0, |f: f64, (g, n)| f.min(held(g) / n))
        .max(0.0)
}

/// The capital state of the tick: one pipeline per enterprise, the order each places per tick
/// and the goods per unit of capital of those orders. The order is a stand-in for the 7.4 logit.
#[derive(Clone, Debug, PartialEq)]
pub struct Capital {
    /// One pipeline per (enterprise, asset class), the class innermost: `[e * classes + a]`.
    pub pipelines: Vec<Pipeline>,
    /// Asset classes per enterprise (ADR 0204).
    pub classes: usize,
    /// Each pipeline's order per tick.
    pub order: Vec<f64>,
    /// Goods per unit of capital of each pipeline's orders, locked when capital is switched
    /// on (ADR 0204: coefficients lock at order).
    pub mix: Vec<Arc<[f64]>>,
    /// Each pipeline's capital at switch-on, the reference of [`Capital::factor`].
    base: Vec<f64>,
    /// Per enterprise, the part of its orders at switch-on that its base surplus covers, above 1 where it covers them
    /// with some to spare. Its country's owners pay the part that it doesn't ([`Capital::external`], RFC 0650).
    pub own: Vec<f64>,
    /// The 7.4 order rule rewriting `order` each quarter, `None` while the stand-in holds
    /// (RFC 0477).
    pub rule: Option<crate::investment_rule::OrderRule>,
}

/// One asset class's schedule (ADR 0204): `stages` Erlang stages of mean total time `mean_time`
/// months, depreciation `delta` a month, and a permit lag of `permit_lag` months.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schedule {
    /// Erlang stages k.
    pub stages: usize,
    /// Mean total time T in months.
    pub mean_time: f64,
    /// Geometric depreciation a month.
    pub delta: f64,
    /// Months an order waits before its first stage.
    pub permit_lag: usize,
}

impl Capital {
    /// Panics unless there is one order and one mix per pipeline and the pipelines are whole
    /// enterprises' sets of `classes`.
    pub fn new(
        pipelines: Vec<Pipeline>,
        classes: usize,
        order: Vec<f64>,
        mix: Vec<Arc<[f64]>>,
    ) -> Self {
        assert_eq!(pipelines.len(), order.len());
        assert_eq!(pipelines.len(), mix.len());
        assert!(classes > 0 && pipelines.len().is_multiple_of(classes));
        let base = pipelines.iter().map(Pipeline::capital).collect();
        let own = vec![f64::INFINITY; pipelines.len() / classes];
        Self {
            pipelines,
            classes,
            order,
            mix,
            base,
            own,
            rule: None,
        }
    }

    /// Pipeline `j` orders `order[j]` units at `mix[j]` every tick, from the steady state of
    /// ADR 0204 that order sustains (`K0 = I / delta`, work in progress per
    /// [`Pipeline::steady_state`]), on the schedule of its class, `schedules[j % classes]`.
    pub fn steady_state(order: Vec<f64>, mix: Vec<Vec<f64>>, schedules: &[Schedule]) -> Self {
        let mix: Vec<Arc<[f64]>> = mix.into_iter().map(Arc::from).collect();
        let n = schedules.len();
        let pipelines = order
            .iter()
            .zip(&mix)
            .enumerate()
            .map(|(j, (&i, m))| {
                let s = schedules[j % n];
                Pipeline::steady_state(s.stages, s.mean_time, s.delta, s.permit_lag, i, m)
            })
            .collect();
        Self::new(pipelines, n, order, mix)
    }

    /// Has every pipeline, as it opened with enterprises that grow by `from` a month, be that of enterprises that grow by `to`
    /// (RFC 0681): what is ordered has to replace what wears out and keep pace. Neither production nor this month's work moves.
    pub(crate) fn sustain_growth(&mut self, from: &[f64], to: &[f64]) {
        for (j, p) in self.pipelines.iter_mut().enumerate() {
            let e = j / self.classes;
            // where output shrinks as fast as capital wears out no stock is large enough
            let bounded = |g: f64| g.max(-0.5 * p.delta);
            let more = p.grow(bounded(from[e]), bounded(to[e]));
            self.base[j] = p.capital;
            self.order[j] *= more;
            if let Some(rule) = &mut self.rule {
                rule.reference[j] *= more;
            }
        }
    }

    /// The orders of a month in which each enterprise's country grew by the factor `by`.
    pub(crate) fn keep_pace(&mut self, by: impl Fn(usize) -> f64) {
        for (e, orders) in self.order.chunks_mut(self.classes).enumerate() {
            let by = by(e);
            orders.iter_mut().for_each(|o| *o *= by);
        }
    }

    /// Moves orders for capital between enterprises for good, each to the part `to` of what it was (RFC 0693).
    pub(crate) fn redirect(&mut self, to: impl Fn(usize) -> f64) {
        for j in 0..self.order.len() {
            let to = to(j / self.classes);
            self.order[j] *= to;
            if let Some(rule) = &mut self.rule {
                rule.reference[j] *= to;
            }
        }
    }

    /// Hands the part `taken` of enterprise `e`'s capital, orders and work in progress to its
    /// government (RFC 0588): what is left keeps its ratio to its base, so production does not move.
    pub(crate) fn hand_over(&mut self, e: usize, taken: f64) {
        let keep = 1.0 - taken;
        self.own[e] /= keep;
        for j in e * self.classes..(e + 1) * self.classes {
            let p = &mut self.pipelines[j];
            p.capital *= keep;
            p.stages.iter_mut().for_each(|w| *w *= keep);
            p.permit.iter_mut().flatten().for_each(|o| o.size *= keep);
            self.order[j] *= keep;
            self.base[j] *= keep;
            if let Some(rule) = &mut self.rule {
                rule.reference[j] *= keep;
            }
        }
    }

    /// The part of what enterprise `e` invests that its country's owners pay it for (RFC 0650).
    pub fn external(&self, e: usize) -> f64 {
        (1.0 - self.own[e]).max(0.0)
    }

    /// Enterprise `e`'s capital, the sum over its classes at switch-on prices.
    pub fn capital_of(&self, e: usize) -> f64 {
        let c = self.classes;
        self.pipelines[e * c..(e + 1) * c]
            .iter()
            .map(Pipeline::capital)
            .sum()
    }

    /// Enterprise `e`'s capital factor on A, `(K/K0)^(1-s_L)` with K summed over its classes;
    /// 1 without a base stock.
    pub fn factor(&self, e: usize, s_l: f64) -> f64 {
        let c = self.classes;
        let k0: f64 = self.base[e * c..(e + 1) * c].iter().sum();
        if k0 > 0.0 {
            libm::pow(self.capital_of(e) / k0, 1.0 - s_l)
        } else {
            1.0
        }
    }

    /// The goods enterprise `e`'s pipelines use this tick at full progress once this tick's
    /// orders are placed: [`Pipeline::goods_demand`] after [`Pipeline::admit`], without placing
    /// them, summed over its classes.
    pub fn need(&self, e: usize, out: &mut [f64]) {
        let c = self.classes;
        if c == 1 {
            return self.pipeline_need(e, out);
        }
        out.fill(0.0);
        let mut one = vec![0.0; out.len()];
        for j in e * c..(e + 1) * c {
            self.pipeline_need(j, &mut one);
            out.iter_mut().zip(&one).for_each(|(o, x)| *o += x);
        }
    }
    fn pipeline_need(&self, e: usize, out: &mut [f64]) {
        let p = &self.pipelines[e];
        p.goods_demand(out);
        let arriving = if p.permit.is_empty() {
            (self.order[e] > 0.0).then(|| (self.order[e], &self.mix[e][..]))
        } else {
            p.permit
                .front()
                .and_then(Option::as_ref)
                .map(|o| (o.size, &o.mix[..]))
        };
        if let Some((size, mix)) = arriving {
            for (x, m) in out.iter_mut().zip(mix) {
                *x += m * size / p.mean_time;
            }
        }
    }

    /// One tick of system 234: each pipeline places its order, draws `fill` times its goods
    /// demand from its enterprise's stocks `held(e, g)`, at most what the enterprise holds, and
    /// moves its work on by `fill` ([`fill`]), one class after another. Returns the
    /// capital-equivalent work paid per pipeline, and what each enterprise draws of each good, in
    /// blocks in the order of the pipelines, which the caller takes from the stocks.
    pub fn invest(
        &mut self,
        goods: usize,
        held: impl Fn(usize, usize) -> f64 + Sync,
    ) -> (Vec<f64>, Vec<Vec<Draw>>) {
        let (classes, order, mix) = (self.classes, &self.order, &self.mix);
        let blocks: (Vec<_>, _) = (self.pipelines.par_chunks_mut(classes * BLOCK).enumerate())
            .map(|(b, pipelines)| {
                let (mut need, mut left) = (vec![0.0; goods], vec![0.0; goods]);
                let (mut paid, mut drawn) = (Vec::with_capacity(pipelines.len()), Vec::new());
                for (at, p) in pipelines.iter_mut().enumerate() {
                    let j = b * BLOCK * classes + at;
                    let e = j / classes;
                    if at % classes == 0 {
                        (left.iter_mut().enumerate()).for_each(|(g, x)| *x = held(e, g));
                    }
                    if p.permit.is_empty() {
                        if order[j] > 0.0 {
                            p.join(order[j], &mix[j]);
                        }
                    } else {
                        p.admit((order[j] > 0.0).then(|| Order {
                            size: order[j],
                            mix: Arc::clone(&mix[j]),
                        }));
                    }
                    p.goods_demand(&mut need);
                    let f = fill(&need, |g| left[g]);
                    for (g, (&n, left)) in need.iter().zip(&mut left).enumerate() {
                        let used = (f * n).min(*left);
                        if used > 0.0 {
                            *left -= used;
                            drawn.push((e, g, used));
                        }
                    }
                    paid.push(p.advance(f));
                }
                (paid, drawn)
            })
            .unzip();
        (blocks.0.concat(), blocks.1)
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.count(self.classes);
        e.count(self.pipelines.len());
        e.each(self.pipelines.len(), |i, e| self.pipelines[i].encode(e));
        e.f64s(&self.order);
        e.f64s(&self.base);
        e.f64s(&self.own);
        e.each(self.mix.len(), |i, e| e.f64s(&self.mix[i]));
        if let Some(r) = &self.rule {
            r.encode(e);
        }
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("capital section tag".into()));
        }
        let classes = d.count()?;
        let n = d.count()?;
        if classes == 0 || !n.is_multiple_of(classes) {
            return Err(DecodeError("capital classes".into()));
        }
        let pipelines = (0..n)
            .map(|_| Pipeline::decode(d))
            .collect::<Result<Vec<_>, _>>()?;
        let order = d.f64s()?;
        if order.len() != n {
            return Err(DecodeError("capital orders".into()));
        }
        let base = d.f64s()?;
        if base.len() != n {
            return Err(DecodeError("capital base".into()));
        }
        let own = d.f64s()?;
        if own.len() * classes != n {
            return Err(DecodeError("capital's own cover".into()));
        }
        let mix = (0..n)
            .map(|_| d.f64s().map(Arc::from))
            .collect::<Result<_, _>>()?;
        let rule = if crate::investment_rule::OrderRule::next(d) {
            let r = crate::investment_rule::OrderRule::decode(d)?;
            if r.reference.len() != n || r.delta.len() != classes {
                return Err(DecodeError("investment rule pipelines".into()));
            }
            Some(r)
        } else {
            None
        };
        Ok(Self {
            pipelines,
            classes,
            order,
            mix,
            base,
            own,
            rule,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(size: f64, price_shift: f64) -> Order {
        Order {
            size,
            mix: Arc::from([0.6 + price_shift, 0.4 - price_shift]),
        }
    }

    #[test]
    fn instant_orders_equal_the_instant_rule_bit_for_bit() {
        let mut p = Pipeline::new(1, 1.0, 0.05, 0, 100.0, 2);
        let mut k = 100.0_f64;
        for t in 0..400 {
            let size = 5.0 + (t % 7) as f64;
            p.step(1.0, Some(order(size, 0.0)));
            k = (1.0 - 0.05) * k + size;
            assert_eq!(p.capital().to_bits(), k.to_bits());
        }
    }

    /// A pipeline that grew before the opening goes on growing by the same rate from its first month, whose work is that of one
    /// that stands still (RFC 0681).
    #[test]
    fn a_growing_pipeline_keeps_its_pace() {
        let (g, mix): (f64, Arc<[f64]>) = (0.0185 / 12.0, Arc::from([0.6, 0.4]));
        let mut p = Pipeline::steady_state(3, 14.0, 0.002, 5, 10.0, &mix);
        // in two steps as in one
        let mut again = p.clone();
        let first = again.grow(0.0, 3.0 * g);
        let both = first * again.grow(3.0 * g, g);
        let once = p.grow(0.0, g);
        assert!((both / once - 1.0).abs() < 1e-12);
        assert!((again.capital() / p.capital() - 1.0).abs() < 1e-12);
        let mut size = 10.0 * once;
        let (mut capital, mut want) = (p.capital(), 10.0);
        for _ in 0..60 {
            let paid = p.step(1.0, Some(order(size, 0.0)));
            assert!((paid / want - 1.0).abs() < 1e-12, "{paid} for {want}");
            assert!((p.capital() / capital - libm::exp(g)).abs() < 1e-12);
            capital = p.capital();
            size *= libm::exp(g);
            want *= libm::exp(g);
        }
    }

    #[test]
    fn goods_and_money_close_with_work_in_progress() {
        let mut p = Pipeline::new(3, 8.0, 0.0, 2, 0.0, 2);
        let (mut ordered, mut paid) = (0.0, 0.0);
        for t in 0..300 {
            let size = if t < 150 { 2.0 + (t % 5) as f64 } else { 0.0 };
            let fill = 0.5 + 0.5 * ((t * 37 % 11) as f64 / 10.0);
            ordered += size;
            paid += p.step(fill, (size > 0.0).then(|| order(size, 0.0)));
            let queued = p.permit_size();
            let in_stages: f64 = p.stage_wip().iter().sum();
            assert!((ordered - (p.capital() + in_stages + queued)).abs() < 1e-9);
            assert!((paid - (p.capital() + p.wip_value())).abs() < 1e-9);
        }
    }

    #[test]
    fn steady_state_2000_pipeline_holds_for_100_years() {
        let mix: Arc<[f64]> = Arc::from([0.6, 0.4]);
        let mut p = Pipeline::steady_state(3, 8.0, 0.02, 2, 10.0, &mix);
        let (k0, w0) = (p.capital(), p.stage_wip().to_vec());
        for _ in 0..400 {
            p.step(
                1.0,
                Some(Order {
                    size: 10.0,
                    mix: Arc::clone(&mix),
                }),
            );
        }
        assert!((p.capital() - k0).abs() < 1e-9 * k0);
        for (a, b) in p.stage_wip().iter().zip(&w0) {
            assert!((a - b).abs() < 1e-9 * b);
        }
    }

    #[test]
    fn price_shock_after_order_keeps_pre_shock_coefficients() {
        let mut p = Pipeline::new(3, 6.0, 0.0, 0, 0.0, 2);
        p.step(1.0, Some(order(10.0, 0.0)));
        p.step(1.0, None);
        // Shock: the next order is chosen at new prices; units already beyond stage 1 are untouched.
        p.step(1.0, Some(order(10.0, 0.2)));
        assert_eq!(p.stage_mix[4..], [0.6, 0.4]);
        assert!(p.stage_mix[0] > 0.6);
    }

    #[test]
    fn need_is_the_goods_demand_once_the_order_is_placed() {
        for lag in [0, 2] {
            let mut p = Pipeline::steady_state(3, 6.0, 0.02, lag, 4.0, &Arc::from([0.7, 0.3]));
            p.step(1.0, Some(order(9.0, 0.1)));
            let c = Capital::new(vec![p.clone()], 1, vec![5.0], vec![Arc::from([0.2, 0.8])]);
            let mut need = [0.0; 2];
            c.need(0, &mut need);
            p.admit(Some(order(5.0, -0.4)));
            let mut after = [0.0; 2];
            p.goods_demand(&mut after);
            for (a, b) in need.iter().zip(&after) {
                assert!(
                    (a - b).abs() < 1e-12 * b.max(1.0),
                    "lag {lag}: {need:?} {after:?}"
                );
            }
        }
    }

    #[test]
    fn fill_is_the_scarcest_good_and_one_without_need() {
        assert_eq!(fill(&[2.0, 0.0, 4.0], |g| [1.0, 0.0, 3.0][g]), 0.5);
        assert_eq!(fill(&[2.0, 4.0], |_| 10.0), 1.0);
        assert_eq!(fill(&[0.0, 0.0], |_| 0.0), 1.0);
    }

    /// Goods drawn at the switch-on prices the mix was set at equal the work paid, whatever
    /// the stocks cover, and the work paid at full stocks is the pipeline's whole goods demand.
    #[test]
    fn goods_drawn_are_worth_the_work_paid() {
        let price = [2.0, 0.5];
        let mix = vec![0.25 / price[0], 0.75 / price[1]];
        let mut c = Capital::steady_state(vec![6.0, 3.0], vec![mix.clone(); 2], &[SCHEDULE]);
        let mut stock = [[40.0, 9.0], [1e9, 1e9]];
        for t in 0..60 {
            let mut drawn = [[0.0; 2]; 2];
            let (paid, taken) = c.invest(2, |e, g| stock[e][g]);
            (taken.iter().flatten()).for_each(|&(e, g, q)| drawn[e][g] += q);
            for e in 0..2 {
                let value: f64 = (0..2).map(|g| drawn[e][g] * price[g]).sum();
                assert!(
                    (value - paid[e]).abs() <= 1e-12 * paid[e].max(1.0),
                    "tick {t}"
                );
                for g in 0..2 {
                    stock[e][g] -= drawn[e][g];
                    assert!(stock[e][g] >= 0.0);
                }
            }
            assert!((paid[1] - 3.0).abs() < 1e-9, "tick {t}: {}", paid[1]);
            stock[0] = [stock[0][0] + 2.0, stock[0][1] + 2.0];
        }
        assert!(c.pipelines[0].capital() < c.pipelines[1].capital() * 2.0);
    }

    const SCHEDULE: Schedule = Schedule {
        stages: 3,
        mean_time: 6.0,
        delta: 0.02,
        permit_lag: 1,
    };

    /// Two classes per enterprise: each pipeline runs on its own schedule and goods, a short
    /// stock of one class's good slows that class alone, the factor reads the summed stock, and
    /// the section round-trips.
    #[test]
    fn classes_run_on_their_own_schedules_and_goods() {
        let slow = Schedule {
            stages: 3,
            mean_time: 24.0,
            delta: 0.002,
            permit_lag: 0,
        };
        let fast = Schedule {
            stages: 1,
            mean_time: 6.0,
            delta: 0.013,
            permit_lag: 0,
        };
        let mix = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let mut c = Capital::steady_state(vec![2.0, 3.0], mix, &[slow, fast]);
        assert_eq!(c.classes, 2);
        assert!((c.capital_of(0) - (2.0 / 0.002 + 3.0 / 0.013)).abs() < 1e-9);
        let mut need = [0.0; 2];
        c.need(0, &mut need);
        assert!(
            (need[0] - 2.0).abs() < 1e-9 && (need[1] - 3.0).abs() < 1e-9,
            "{need:?}"
        );
        let mut out = Encoder::default();
        c.encode(&mut out);
        let bytes = out.into_bytes();
        assert_eq!(Capital::decode(&mut Decoder::new(&bytes)).unwrap(), c);
        // no stock of good 0: the slow class stops, the fast one keeps its pace
        let (paid, _) = c.invest(2, |_, g| [0.0, 1e9][g]);
        assert_eq!(paid[0], 0.0);
        assert!((paid[1] - 3.0).abs() < 1e-9, "{paid:?}");
        assert!(c.factor(0, 0.5) < 1.0);
    }

    #[test]
    fn rationing_slows_progress_in_proportion() {
        let mut full = Pipeline::new(2, 4.0, 0.0, 0, 0.0, 2);
        let mut half = full.clone();
        full.step(1.0, Some(order(8.0, 0.0)));
        half.step(0.5, Some(order(8.0, 0.0)));
        assert!((half.stage_wip()[0] - 8.0 * (1.0 - 0.5 * 0.5)).abs() < 1e-12);
        assert!(full.stage_wip()[0] < half.stage_wip()[0]);
    }
}
