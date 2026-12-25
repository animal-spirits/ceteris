//! System 244, firm entry and exit (DESIGN 7.4, RFC 0590).

use super::*;

/// System 244 (`specs/econ/SPEC.md`, Firm entry and exit): each month every enterprise's surplus over its
/// wage relative to the base, and the share of its debt that was written off; in the last month of a
/// quarter, the step of its firms ([`Cell::step`]). The surplus is value added at posted prices less
/// the wage bill. The debt is the overdraft and the term loan (RFC 0589). A no-op with the
/// section off.
///
/// [`Cell::step`]: crate::entry_exit::Cell::step
pub fn firms(w: &mut EconWorld, tick: u32) {
    if w.firms.is_none() {
        return;
    }
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let (ng, n) = (inp.n_goods(), inp.n_enterprises());
    let buyer = buyer_index(w);
    let index = buyer.as_deref().unwrap_or(&w.price_index);
    let mut written_off = vec![0i128; w.ledger.n_accounts()];
    for x in w.ledger.journal().iter().filter(|x| x.flow == WRITE_OFF) {
        written_off[x.to.0 as usize] += i128::from(x.amount);
    }
    let unit = w.currencies.as_ref().map(|c| c.unit.as_slice());
    let (mut returns, mut failed) = (vec![0.0; n], vec![0.0; n]);
    let (mut rolled, mut forbearance) = (vec![0.0; n], vec![0.0; n]);
    for e in 0..n {
        let ent = &inp.enterprises;
        let (i, g) = (ent.province[e] as usize, usize::from(ent.good[e]));
        let c = inp.country_of(i);
        let row = i * ng..(i + 1) * ng;
        let price = w.markets.price[i * ng + g];
        let p_va = value_added_price(price, |k| lay.coef[e][k], &index[row], lay.a_va[e]);
        let surplus = p_va * lay.a_va[e] * w.output[e] - w.wage_bill(e);
        let base = ent.va0[e] * (1.0 - inp.ent_s_l(e));
        let real = surplus / base * (inp.provinces.w0[i] / w.wage[i]);
        // no one can lose more than its base surplus for long, and an unreachable input prices at infinity
        returns[e] = if real.is_finite() {
            real.max(-1.0)
        } else {
            -1.0
        };

        let account = lay.accounts.enterprise[e];
        let overdraft = -w.ledger.money(account).min(0);
        let lost = w.scratch.lost_loans.get(e).copied().unwrap_or(0);
        let term = w.banks.as_ref().map_or(0, |b| b.loans[e]) + lost;
        let gone = written_off[account.0 as usize] as f64;
        let debt = gone + overdraft as f64 + term as f64;
        if debt > 0.0 {
            let cap = loss_cap(lay.ent_loss_cap[e], unit.map_or(1.0, |u| u[c]));
            failed[e] = gone / debt;
            rolled[e] = (overdraft - cap).max(0) as f64 / debt;
        }
        let book = w.banks.as_ref().and_then(|b| b.books[c].as_ref());
        forbearance[e] = book.map_or(0.0, |b| b.zombie_share());
    }
    // without a central bank no nominal rate answers inflation, so the real rate is the spread alone
    let mut cost = policy::cost_of_capital(w);
    if let Some(m) = &w.monetary {
        for (c, r) in cost.iter_mut().enumerate() {
            *r = (*r - m.inflation(c)).max(0.0);
        }
    }
    let country: Vec<usize> = (inp.enterprises.province.iter())
        .map(|&i| inp.country_of(i as usize))
        .collect();
    let firms = w.firms.as_mut().expect("checked");
    firms.observe(&returns, &failed, &cost);
    if tick % 3 == 2 {
        firms.step(&rolled, &forbearance, &country);
    }
}
