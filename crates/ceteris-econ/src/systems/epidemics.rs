use super::*;
use crate::epidemic::{INCOME_2000, KIND, MONTHS, Outbreak, PAST, Setting, YEARLY, deadliness};
use crate::pop::N_AGE;
use ceteris_core::event::Event;

/// System 226: the month of every running epidemic, and those that break out (RFC 0669). Leaves the deaths to demography and
/// the lost hours of work to the next month's production. A no-op with the section off.
pub fn epidemics(w: &mut EconWorld, ctx: &Ctx) {
    let (Some(mut state), Some((_, cohorts))) = (w.epidemics.take(), &w.pop) else {
        return;
    };
    let inp = &*w.inputs;
    let (np, nc) = (inp.n_provinces(), inp.n_countries());
    let ages: Vec<[f64; N_AGE]> = (0..np)
        .map(|p| core::array::from_fn(|a| cohorts.in_bands(p, a..a + 1) as f64))
        .collect();
    let living: Vec<f64> = ages.iter().map(|x| x.iter().sum()).collect();
    let world: f64 = living.iter().sum();
    let mut persons = vec![0.0; nc];
    for (p, n) in living.iter().enumerate() {
        persons[inp.country_of(p)] += n;
    }
    // a country's mean risk, over a floor of one person
    let risk = |past: usize| -> Vec<f64> {
        let mut sum = vec![0.0; nc];
        for (p, n) in ages.iter().enumerate() {
            for (a, n) in n.iter().enumerate() {
                sum[inp.country_of(p)] += n * PAST[past].risk(a);
            }
        }
        (sum.iter().zip(&persons))
            .map(|(s, n)| s / n.max(1.0))
            .collect()
    };
    let income = {
        let opening: f64 =
            inp.enterprises.va0.iter().sum::<f64>() / inp.pops.population.iter().sum::<f64>();
        INCOME_2000 * output_and_potential(w).0.iter().sum::<f64>() / world / opening
    };
    let heads: Vec<f64> = persons.iter().map(|n| n.max(1.0)).collect();

    let monthly = 1.0 - libm::pow(1.0 - YEARLY, 1.0 / 12.0);
    for (p, n) in living.iter().enumerate() {
        let mut draw = ctx.stream(KIND, EntityId(p as u32));
        if draw.uniform() >= monthly * n / world {
            continue;
        }
        let rate = deadliness(draw.uniform());
        let past = ((draw.uniform() * PAST.len() as f64) as usize).min(PAST.len() - 1);
        let c = inp.country_of(p);
        let risk = risk(past);
        let at = Setting {
            persons: &heads,
            risk: &risk,
            income,
        };
        let deaths = rate / 1000.0 * f64::from(MONTHS) / 12.0;
        state
            .running
            .push(Outbreak::that_kills(past, deaths, c, at));
        w.events.push(Event {
            tick: ctx.tick,
            system: ctx.system,
            kind: crate::events::OUTBREAK,
            subject: EntityId(c as u32),
            value: rate,
        });
    }

    let mut working = vec![1.0; nc];
    let mut dies = vec![
        0.0;
        if state.running.is_empty() {
            0
        } else {
            np * N_AGE
        }
    ];
    let mut dead = 0.0;
    for o in &mut state.running {
        let risk = risk(o.past);
        let month = o.month(Setting {
            persons: &heads,
            risk: &risk,
            income,
        });
        dead += (month.deaths.iter().zip(&persons))
            .map(|(d, n)| d * n)
            .sum::<f64>();
        for (left, idle) in working.iter_mut().zip(&month.idle) {
            *left *= 1.0 - idle;
        }
        for (k, q) in dies.iter_mut().enumerate() {
            let c = inp.country_of(k / N_AGE);
            if risk[c] > 0.0 {
                *q += (month.deaths[c] / risk[c] * PAST[o.past].risk(k % N_AGE)).min(1.0);
            }
        }
    }
    if dead > 0.0 {
        w.events.push(Event {
            tick: ctx.tick,
            system: ctx.system,
            kind: crate::events::DISEASE_DEATHS,
            subject: EntityId(0),
            value: 1000.0 * dead / world,
        });
    }
    state.idle = if state.running.is_empty() {
        Vec::new()
    } else {
        working.iter().map(|left| 1.0 - left).collect()
    };
    state.running.retain(|o| !o.over());
    w.scratch.epidemic_deaths = dies;
    w.epidemics = Some(state);
}
