//! RFC 0584's tests: the labour market by skill and by sector.

use super::*;
use crate::edit::{EditError, apply_edit};
use crate::fixture::with_skills;
use crate::sections::switch;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

/// The fixture with its tables, and either split of the labour market on.
pub(super) fn world_with(skills: bool, sectors: bool) -> EconWorld {
    let mut w = EconWorld::new(
        Arc::new(with_skills(small_world())),
        EconParams::default(),
        TradeParams::default(),
    );
    for (on, name) in [
        (skills, "section.skills"),
        (sectors, "section.sector_switching"),
    ] {
        switch(&mut w, name, f64::from(u8::from(on))).unwrap();
    }
    w
}

fn sim(w: EconWorld) -> Sim<EconWorld> {
    Sim::new(w, crate::systems::schedule(), crate::systems::SEED)
}

fn run(w: EconWorld, ticks: u32) -> Sim<EconWorld> {
    let mut s = sim(w);
    s.run_until(ticks).unwrap_or_else(|v| panic!("{v}"));
    s
}

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1e-300)
}

/// Whichever split is on, an enterprise pays, employs and draws on what it does without it.
#[test]
fn the_segments_start_at_the_province_market() {
    let off = world_with(false, false);
    assert!(off.segments.is_none());
    for (skills, sectors) in [(true, false), (false, true), (true, true)] {
        let w = world_with(skills, sectors);
        assert_eq!(w.employment, off.employment);
        for e in 0..w.inputs().n_enterprises() {
            assert!(near(w.wage_bill(e), off.wage_bill(e), 1e-12), "{e}");
        }
        for i in 0..w.inputs().n_provinces() {
            assert!(near(w.labour_supply(i), off.labour_supply(i), 1e-12));
        }
    }
}

/// Mean earnings of a graduate over another worker's in country `c`.
fn premium(w: &EconWorld, c: usize) -> f64 {
    let inp = w.inputs();
    let s = w.segments.as_ref().unwrap();
    let (mut pay, mut heads) = ([0.0; 2], [0.0; 2]);
    for e in 0..inp.n_enterprises() {
        let i = inp.enterprises.province[e] as usize;
        if inp.country_of(i) == c {
            for (k, x) in pay.iter_mut().enumerate() {
                *x += s.pay(inp, e, k, w.wage[i]);
            }
        }
    }
    for (k, &i) in inp.pops.province.iter().enumerate() {
        if inp.country_of(i as usize) == c {
            heads[s.skill_of(inp.pops.edu[k])] += w.employed[k];
        }
    }
    pay[1] / heads[1] / (pay[0] / heads[0])
}

#[test]
fn graduates_start_at_their_premium_and_more_of_them_lower_it() {
    // `employed` holds the pack's people until the first month
    let w = world_with(true, false);
    for c in 0..w.inputs().n_countries() {
        assert!(near(premium(&w, c), 2.0, 1e-9), "{}", premium(&w, c));
    }
    let more = {
        let mut w = world_with(true, false);
        for (k, &e) in w.inputs().pops.edu.clone().iter().enumerate() {
            if e == 2 {
                w.people.labour_force[k] *= 1.2;
            }
        }
        let (inp, e) = (Arc::clone(&w.inputs), w.params.edu_eff);
        w.people.weigh(&inp, &e);
        w
    };
    let (a, b) = (run(w, 120), run(more, 120));
    for c in 0..a.world().inputs().n_countries() {
        let (a, b) = (premium(a.world(), c), premium(b.world(), c));
        assert!(b < 0.99 * a, "country {c}: {a} to {b}");
    }
}

/// Wages paid are wages received, each skill's by its own pops.
#[test]
fn each_skill_is_paid_its_own_wages() {
    let s = run(world_with(true, true), 12);
    let w = s.world();
    let inp = w.inputs();
    let seg = w.segments.as_ref().unwrap();
    for i in 0..inp.n_provinces() {
        for k in 0..2 {
            let bill: f64 = w
                .layout()
                .enterprises(i)
                .map(|e| seg.pay(inp, e, k, w.wage[i]))
                .sum();
            let employed: f64 = w
                .layout()
                .pops(i)
                .filter(|&p| seg.skill_of(inp.pops.edu[p]) == k)
                .map(|p| w.employed[p])
                .sum();
            assert_eq!(bill > 0.0, employed > 0.0, "province {i} skill {k}");
        }
    }
}

/// Demand for one good falls for good in every country, for three goods in turn. Beside the run without the fall, two years on the
/// sector's pay has followed its sales by about P339's source, a twentieth, and its workers leave it slowly (RFC 0698).
#[test]
fn a_sector_that_loses_demand_loses_workers_and_little_pay() {
    let start = |good: usize, shock: f64| {
        let mut w = world_with(false, true);
        for c in 0..w.inputs().n_countries() {
            let shift = Edit {
                tick: 0,
                source: EditSource::User,
                god: false,
                kind: EditKind::Param,
                target: format!("econ.alpha.{c}.{good}"),
                value: shock,
                op: EditOp::Mul,
                query: None,
            };
            apply_edit(&mut w, &shift).unwrap();
        }
        sim(w)
    };
    // logs of a sector's sales, of its mean pay and of its share of the workers
    let at = |s: &mut Sim<EconWorld>, good: usize, months: u32| {
        s.run_until(months).unwrap_or_else(|v| panic!("{v}"));
        let w = s.world();
        let (seg, inp) = (w.segments.as_ref().unwrap(), w.inputs());
        let (mut sales, mut pay, mut jobs) = (0.0, 0.0, 0.0);
        for (e, &i) in inp.enterprises.province.iter().enumerate() {
            let i = i as usize;
            if usize::from(inp.enterprises.good[e]) == good {
                sales += w.output[e] * w.markets.price[i * inp.n_goods() + good];
                pay += w.employment[e] * seg.wage_of(i, good as u8, 0);
                jobs += w.employment[e];
            }
        }
        let np = inp.n_provinces();
        let share = (0..np).map(|i| seg.share_of(i, good as u8, 0)).sum::<f64>();
        [sales, pay / jobs, share].map(f64::ln)
    };
    let mut sums = [0.0; 2];
    for good in [2, 3, 4] {
        let (mut without, mut with) = (start(good, 1.0), start(good, 0.8));
        let mut moved = |months: u32| {
            let (a, b) = (at(&mut without, good, months), at(&mut with, good, months));
            [0, 1, 2].map(|k| b[k] - a[k])
        };
        let (two, twenty) = (moved(24), moved(240));
        println!("good {good}: after two years {two:.4?}, after twenty {twenty:.4?}");
        assert!(two[0] < -0.03 && two[1] < 0.0 && twenty[2] < two[2]);
        assert!(twenty[2] < 0.5 * twenty[0]);
        sums = [sums[0] + two[0], sums[1] + two[1]];
    }
    let follows = sums[1] / sums[0];
    assert!((0.025..0.1).contains(&follows), "{follows}");
}

/// With frictionless settings each skill's wage clears its own market at the natural rate.
#[test]
fn frictionless_wages_clear_each_skill() {
    let mut w = EconWorld::new(
        Arc::new(with_skills(small_world())),
        EconParams::frictionless(),
        TradeParams::default(),
    );
    switch(&mut w, "section.skills", 1.0).unwrap();
    let s = run(w, 24);
    let w = s.world();
    let (inp, seg) = (w.inputs(), w.segments.as_ref().unwrap());
    let mut cleared = 0;
    for i in 0..inp.n_provinces() {
        let u = inp.countries.u_star[inp.country_of(i)];
        let short = w.layout().enterprises(i).any(|e| w.scratch.short[e] != 0);
        for p in w.layout().pops(i).filter(|_| !short) {
            let rate = w.employed[p] / w.people.labour_force[p];
            assert!(
                near(rate, 1.0 - u, 1e-6),
                "province {i} pop {p}: {rate} of {}",
                1.0 - u
            );
            cleared += 1;
        }
    }
    assert!(cleared > 0);
    assert!((0..seg.n_skills()).all(|k| seg.wage_of(0, 0, k) > 0.0));
}

#[test]
fn slow_workers_and_frictionless_settings_exclude_each_other() {
    let excludes = |target: &str, other: &str| {
        Err(EditError::Excludes {
            target: target.into(),
            other: other.into(),
        })
    };
    let mut w = EconWorld::new(
        Arc::new(small_world()),
        EconParams::frictionless(),
        TradeParams::default(),
    );
    assert_eq!(
        switch(&mut w, "section.sector_switching", 1.0),
        excludes("section.sector_switching", "frictionless")
    );
    let frictionless = Edit {
        tick: 0,
        source: EditSource::User,
        god: false,
        kind: EditKind::Switch,
        target: "frictionless".into(),
        value: 1.0,
        op: EditOp::Set,
        query: None,
    };
    assert_eq!(
        apply_edit(&mut world_with(false, true), &frictionless),
        excludes("frictionless", "section.sector_switching")
    );
}

#[test]
fn the_skill_split_is_refused_without_its_table() {
    let mut w = world();
    assert_eq!(
        switch(&mut w, "section.skills", 1.0),
        Err(EditError::NoTable {
            target: "section.skills".into(),
            table: "econ_sector_skill".into(),
        })
    );
    assert!(w.segments.is_none());
}

#[test]
fn the_segments_survive_a_snapshot() {
    let s = run(world_with(true, true), 14);
    let (bytes, back) = round_trip(s.world());
    assert_eq!(canonical(12, &back), bytes);
    assert_eq!(back.segments, s.world().segments);
}
