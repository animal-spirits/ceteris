//! The test of RFC 0734: school budgets count in a run.

use super::*;
use crate::fiscal::EDUCATION;
use crate::fixture::{small_world, with_population};
use crate::pop::STUDENT_BANDS;
use crate::sections::switch;
use crate::systems::{SEED, schedule};

/// Persons aged 10 to 34 of the first country by education after three years, when its government spends `more` times as much of its
/// budget on schools from the second year on.
fn schooled(more: f64) -> [u64; crate::pop::N_EDU] {
    let inputs = with_population(small_world());
    let nc = inputs.n_countries();
    let mut w = EconWorld::new(
        Arc::new(inputs),
        EconParams::default(),
        TradeParams::default(),
    );
    switch(&mut w, "section.population", 1.0).unwrap();
    let mut sim = Sim::new(w.with_fiscal(government(nc)), schedule(), SEED);
    sim.run_until(13).unwrap_or_else(|v| panic!("{v}"));
    sim.world_mut().fiscal.as_mut().unwrap().spending_share[0][EDUCATION] *= more;
    sim.run_until(37).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let (_, cohorts) = w.pop.as_ref().unwrap();
    let mut out = [0; crate::pop::N_EDU];
    for p in (0..w.inputs().n_provinces()).filter(|&p| w.inputs().country_of(p) == 0) {
        for (e, out) in out.iter_mut().enumerate() {
            *out += STUDENT_BANDS
                .flat_map(|a| [cohorts.get(p, a, 0, e), cohorts.get(p, a, 1, e)])
                .sum::<u64>();
        }
    }
    out
}

#[test]
fn a_government_that_spends_more_on_schools_gets_more_people_through_them() {
    let (without, with) = (schooled(1.0), schooled(1.5));
    let share = |x: [u64; crate::pop::N_EDU]| {
        x[2..].iter().sum::<u64>() as f64 / x.iter().sum::<u64>() as f64
    };
    assert!(share(with) > share(without) + 0.001, "{with:?} {without:?}");
}
