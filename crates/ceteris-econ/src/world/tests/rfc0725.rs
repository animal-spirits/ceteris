//! The tests of RFC 0725: a scenario caps who comes into a country, or changes how easily people move between two.

use super::*;
use crate::edit::{EditError, apply_edit};
use crate::migration::{DIASPORA, IRREGULAR};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

fn edit(kind: EditKind, op: EditOp, target: &str, tick: u32, value: f64) -> Edit {
    Edit {
        tick,
        kind,
        query: None,
        target: target.into(),
        op,
        value,
        source: EditSource::User,
        god: false,
    }
}

fn cap(c: usize, tick: u32, persons: f64) -> Edit {
    let target = format!("admission_cap.{c}");
    edit(EditKind::Policy, EditOp::Set, &target, tick, persons)
}

/// The persons of each origin country settled in country `c` since the start.
fn settled(sim: &Sim<EconWorld>, c: usize) -> u64 {
    let m = sim.world().migration.as_ref().unwrap();
    let nc = m.accounts.len();
    (0..nc).map(|o| m.diaspora[o * nc + c]).sum()
}

/// From the sixth month on country 1 lets in 24 a year: 2 a month, whoever came before. Beyond them only a tenth of those turned
/// away come. Nobody is lost, and until the sixth month the run is the one without the cap.
#[test]
fn a_cap_holds_from_the_month_it_is_set() {
    let (mut base, mut capped) = (migration_sim(u64::MAX), migration_sim(u64::MAX));
    for sim in [&mut base, &mut capped] {
        sim.world_mut().pop.as_mut().unwrap().0 = Default::default();
        sim.run_until(6).unwrap_or_else(|v| panic!("{v}"));
    }
    assert_eq!(base.state_hash(), capped.state_hash());
    let (before, people) = (
        settled(&capped, 1),
        capped.world().pop.as_ref().unwrap().1.total(),
    );
    assert!(before > 24);
    apply_edit(capped.world_mut(), &cap(1, 6, 24.0)).unwrap();
    let m = capped.world().migration.as_ref().unwrap();
    assert_eq!((m.chi, m.z), (DIASPORA, IRREGULAR));
    for month in 6..30 {
        capped
            .run_until(month + 1)
            .unwrap_or_else(|v| panic!("{v}"));
        let used = capped.world().migration.as_ref().unwrap().accounts[1].used;
        assert!(
            used <= 2 * u64::from(month % 12 + 1),
            "month {month}: {used}"
        );
    }
    base.run_until(30).unwrap_or_else(|v| panic!("{v}"));
    let came = |sim: &Sim<EconWorld>| (settled(sim, 1) - before) as f64;
    let turned_away = came(&base) - 48.0;
    let irregular = came(&capped) - 48.0;
    assert!(
        (irregular / turned_away - IRREGULAR).abs() < 0.02,
        "{irregular} of {turned_away} came all the same"
    );
    assert_eq!(people, capped.world().pop.as_ref().unwrap().1.total());
}

/// Twice as easy, twice as many go in the first month, and nobody else's way changes by as much as a hundredth.
#[test]
fn the_ease_of_moving_is_the_odds_of_a_move() {
    let flows = |factor: f64| {
        let mut w = migration_sim(u64::MAX).world().clone();
        let ease = edit(
            EditKind::Policy,
            EditOp::Mul,
            "migration_ease.0.1",
            0,
            factor,
        );
        apply_edit(&mut w, &ease).unwrap();
        let m = w.migration.unwrap();
        let from = (0..m.v.len())
            .find(|&p| w.inputs.country_of(p) == 0)
            .unwrap();
        let s = crate::migration::shares(&m.v, &m.choice, from, m.beta, m.nu);
        let to = |c: usize| -> f64 {
            (m.choice.destinations(from).iter().zip(&s))
                .filter(|&(&d, _)| d as usize != from && w.inputs.country_of(d as usize) == c)
                .map(|(_, s)| s)
                .sum()
        };
        let stay = s[m.choice.stay(from)];
        [to(1) / stay, to(2) / stay]
    };
    let (base, eased, harder) = (flows(1.0), flows(2.0), flows(0.1));
    assert!((eased[0] / base[0] - 2.0).abs() < 1e-9);
    assert!((harder[0] / base[0] - 0.1).abs() < 1e-9);
    assert!((eased[1] / base[1] - 1.0).abs() < 1e-9);
}

/// What the edits refuse, each by name: a run without migration, a country that isn't there, a cap below nobody, a share beyond
/// one, either share before there is a cap, and an ease that is set where it can only be multiplied.
#[test]
fn what_cannot_be_is_refused() {
    let set = |t: &str, v| edit(EditKind::Policy, EditOp::Set, t, 0, v);
    let times = |t: &str, v| edit(EditKind::Policy, EditOp::Mul, t, 0, v);
    let share = |v| {
        edit(
            EditKind::Param,
            EditOp::Set,
            "migration.irregular_share",
            0,
            v,
        )
    };
    let mut still = world();
    for e in [cap(0, 0, 1.0), times("migration_ease.0.1", 2.0), share(0.1)] {
        let refused = apply_edit(&mut still, &e);
        assert!(matches!(refused, Err(EditError::NeedsSection { .. })));
    }
    let mut w = migration_sim(u64::MAX).world().clone();
    assert!(matches!(
        apply_edit(&mut w, &share(0.1)),
        Err(EditError::NeedsSection { .. })
    ));
    assert!(matches!(
        apply_edit(&mut w, &set("migration_ease.0.1", 2.0)),
        Err(EditError::OnlyMul(_))
    ));
    for e in [
        cap(99, 0, 1.0),
        cap(0, 0, -1.0),
        cap(0, 0, f64::NAN),
        times("migration_ease.0.99", 2.0),
        times("migration_ease.0.1", 0.0),
    ] {
        let refused = apply_edit(&mut w, &e);
        assert!(matches!(refused, Err(EditError::OutOfRange(_))), "{e:?}");
    }
    assert!(!w.migration.as_ref().unwrap().capped());
    apply_edit(&mut w, &cap(0, 0, 1e18)).unwrap();
    apply_edit(&mut w, &share(0.2)).unwrap();
    assert!(apply_edit(&mut w, &share(1.1)).is_err());
    // a second cap leaves what was set
    apply_edit(&mut w, &cap(1, 0, 10.0)).unwrap();
    assert_eq!(w.migration.as_ref().unwrap().z, 0.2);
}
