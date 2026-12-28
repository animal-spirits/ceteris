//! System 236, house prices and home building (DESIGN 9.10, RFC 0611).

use super::*;

/// System 236 (`specs/money/SPEC.md`, Housing): a month of every province's house price and homes, on its real
/// value added a head and the mortgage rate less expected inflation ([`crate::housing::Housing::step`]). The order
/// rule reads the homes started at the quarter's end ([`investment_order`]). With banks on, households then borrow against
/// their homes ([`banking::lend_for_homes`], RFC 0612). A no-op with the section off.
pub fn housing(w: &mut EconWorld) {
    if w.housing.is_none() {
        return;
    }
    let (inp, rate) = (&*w.inputs, real_mortgage_rate(w));
    let n = inp.n_provinces();
    let own: Vec<u32> = (0..n as u32).collect();
    let income = output_and_potential_by(w, &own, n).0;
    let mut persons = vec![0.0; n];
    for (k, &i) in inp.pops.province.iter().enumerate() {
        persons[i as usize] += w.people.population[k];
    }
    let rate: Vec<f64> = (0..n).map(|i| rate[inp.country_of(i)]).collect();
    let limit: Vec<f64> = match &w.banks {
        Some(b) => (0..n)
            .map(|i| b.books[inp.country_of(i)].as_ref())
            .map(|b| b.map_or(0.0, |b| b.home_limit))
            .collect(),
        None => vec![0.0; n],
    };
    let housing = w.housing.as_mut().expect("checked");
    housing.step(&income, &persons, &rate, &limit);
    let level = price_levels(w);
    let housing = w.housing.as_ref().expect("checked");
    let homes = housing.stock.clone();
    let value: Vec<f64> = (0..n)
        .map(|i| libm::exp(housing.price[i]) * homes[i] * level[w.inputs.country_of(i)])
        .collect();
    let mut dearer = vec![0.0; w.inputs.n_countries()];
    for i in 0..n {
        dearer[w.inputs.country_of(i)] = rate[i] - housing.rate[i];
    }
    banking::lend_for_homes(w, &value, &homes, &dearer);
}

/// Moves each government's limit on mortgages (RFC 0660), before the month's prices read it, on the loans and mortgages that its
/// banks hold and the month's GDP. A no-op with the section off.
pub(super) fn limit_lending(w: &mut EconWorld, ctx: &Ctx) {
    if w.lending_limits.is_none() {
        return;
    }
    let (output, level) = (output_and_potential(w).0, price_levels(w));
    let (Some(limits), Some(banks)) = (&mut w.lending_limits, &mut w.banks) else {
        return;
    };
    for (c, book) in banks.books.iter_mut().enumerate() {
        let u = ctx
            .stream(crate::lending_limits::KIND, EntityId(c as u32))
            .uniform();
        let Some(book) = book else { continue };
        let credit = to_numeraire_wide(book.loans.iter().chain(&book.mortgages).sum());
        let gdp = 12.0 * output[c] * level[c];
        limits.record(c, if gdp > 0.0 { credit / gdp } else { 0.0 });
        let next = limits.step(c, book.home_limit, u, crate::banks::MOST_HOME_LIMIT);
        if next != book.home_limit {
            w.events.push(Event {
                tick: ctx.tick,
                system: ctx.system,
                kind: crate::events::LENDING_LIMIT,
                subject: EntityId(c as u32),
                value: next - book.home_limit,
            });
            book.home_limit = next;
        }
    }
}
