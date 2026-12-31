//! Ensemble runner (`specs/workbench/SPEC.md`, Ensembles and common random numbers): member k
//! draws its dynamic parameters from the register priors, and runs as a lone world to the
//! horizon, one member after another, each with the full thread pool.

use std::sync::Arc;

use rayon::prelude::*;

use ceteris_core::invariant::Violation;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_core::snapshot::Hash;
use ceteris_run::attribution::shapley;
use ceteris_run::ensemble::{ParamPrior, member_edits};
use ceteris_run::{Edit, ReplayError};
use ceteris_trade::TradeParams;

use crate::channels::Channel;
use crate::edit::{EditError, apply_due, member_params};
use crate::inputs::EconInputs;
use crate::params::EconParams;
use crate::systems::check_calendar_blind;
use crate::world::{BlockError, EconWorld};

#[derive(Debug)]
pub enum MemberError {
    Edit(EditError),
    Invariant(Violation),
    /// A block with no stable gain scale at the member's drawn parameters (RFC 0448).
    Limits(BlockError),
    /// A step would read a pack table keyed by calendar date (ADR 0241).
    Calendar(ReplayError),
}

/// One finished member: its draws (the tick-0 edits, for the log), the state hash at the
/// horizon and the caller's outcome read from the final world.
#[derive(Debug)]
pub struct Member<T> {
    pub seed: u64,
    pub edits: Vec<Edit>,
    pub state_hash: Hash,
    pub outcome: T,
}

/// Runs member `seed` of the ensemble to `ticks` over `base` with its drawn parameters, applying
/// the branch's `log` (edits of the branch and its ancestors) at their ticks.
pub fn run_member<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    log: &[Edit],
    seed: u64,
    ticks: u32,
    outcome: impl FnOnce(&EconWorld) -> T,
) -> Result<Member<T>, MemberError> {
    let edits = member_edits(Seed(seed), priors);
    let sim = run_world(inputs, base, (seed, &edits), log, ticks, |_| ())?;
    Ok(Member {
        seed,
        edits,
        state_hash: sim.state_hash(),
        outcome: outcome(sim.world()),
    })
}

/// Member `seed` at tick 0: a world over `base` with the member's draws from `priors` applied,
/// its systems drawing from the member's seed (RFC 0517). The world an ensemble member and a
/// workbench branch of seed `seed` start from.
pub fn member_sim(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    seed: u64,
) -> Result<Sim<EconWorld>, MemberError> {
    world_sim(inputs, base, seed, &member_edits(Seed(seed), priors))
}

fn world_sim(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    seed: u64,
    draws: &[Edit],
) -> Result<Sim<EconWorld>, MemberError> {
    let (p, t) = member_params(base, draws).map_err(MemberError::Edit)?;
    EconWorld::try_sim_seeded(Arc::clone(inputs), p, t, Seed(seed)).map_err(MemberError::Limits)
}

/// A world of member `seed` with its `draws` applied, `setup` run on it at tick 0, and `log`
/// applied at its ticks, stepped to `ticks`.
fn run_world(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    (seed, draws): (u64, &[Edit]),
    log: &[Edit],
    ticks: u32,
    setup: impl FnOnce(&mut EconWorld),
) -> Result<Sim<EconWorld>, MemberError> {
    run_world_observed(inputs, base, (seed, draws), log, ticks, setup, |_| ())
}

/// [`run_world`], with `observe` called on the sim at tick 0 and after every step.
fn run_world_observed(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    (seed, draws): (u64, &[Edit]),
    log: &[Edit],
    ticks: u32,
    setup: impl FnOnce(&mut EconWorld),
    mut observe: impl FnMut(&Sim<EconWorld>),
) -> Result<Sim<EconWorld>, MemberError> {
    let mut sim = world_sim(inputs, base, seed, draws)?;
    setup(sim.world_mut());
    observe(&sim);
    while sim.tick() < ticks {
        let t = sim.tick();
        apply_due(sim.world_mut(), log, t).map_err(MemberError::Edit)?;
        let w = sim.world();
        check_calendar_blind(w.inputs(), w.params(), t + 1).map_err(MemberError::Calendar)?;
        sim.step().map_err(MemberError::Invariant)?;
        observe(&sim);
    }
    Ok(sim)
}

/// Measures the block limits the members of `seeds` read at their draws (ADR 0596) before they
/// run, the distinct parameter sets at the same time: each member then reads its limits from the
/// calibration's block map ([`crate::block::BlockMap::measured`]) instead of measuring them alone
/// while the pool waits on its slowest block (#1055). The measurement is deterministic, so the
/// members are those of a run without it. A member whose draws do not apply, or whose limits
/// fail, is left to report its error when it runs.
fn measure_limits(
    inputs: &EconInputs,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    seeds: &[u64],
) {
    use crate::block::Point;
    let mut sets: Vec<(EconParams, TradeParams)> = Vec::new();
    for &seed in seeds {
        let Ok(set) = member_params(base, &member_edits(Seed(seed), priors)) else {
            continue;
        };
        let point = Point::of(&set.0, &set.1);
        if !sets.iter().any(|(p, t)| Point::of(p, t) == point) {
            sets.push(set);
        }
    }
    if sets.len() < 2 {
        return;
    }
    sets.par_iter().for_each(|(params, trade)| {
        let re = crate::world::re_cells(inputs, trade);
        // a failed measurement is not kept; the member measures again and reports it
        let _ = crate::world::try_run_elasticity(inputs, params, trade, re.as_deref());
    });
}

/// Members for `seeds`, one after another.
pub fn run<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    log: &[Edit],
    seeds: impl IntoIterator<Item = u64>,
    ticks: u32,
    outcome: impl Fn(&EconWorld) -> T,
) -> Result<Vec<Member<T>>, MemberError> {
    let seeds: Vec<u64> = seeds.into_iter().collect();
    measure_limits(inputs, base, priors, &seeds);
    seeds
        .into_iter()
        .map(|seed| run_member(inputs, base, priors, log, seed, ticks, &outcome))
        .collect()
}

/// A branch and its baseline (logs given as `(baseline, branch)`) over the same seeds: member k of both shares the draw (CRN).
#[derive(Debug)]
pub struct Pair<T> {
    pub baseline: Vec<Member<T>>,
    pub branch: Vec<Member<T>>,
}

pub fn run_pair<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    (baseline_log, branch_log): (&[Edit], &[Edit]),
    seeds: &[u64],
    ticks: u32,
    outcome: impl Fn(&EconWorld) -> T,
) -> Result<Pair<T>, MemberError> {
    let go = |log| {
        run(
            inputs,
            base,
            priors,
            log,
            seeds.iter().copied(),
            ticks,
            &outcome,
        )
    };
    Ok(Pair {
        baseline: go(baseline_log)?,
        branch: go(branch_log)?,
    })
}

/// [`run_pair`] with each member's outcome read along the way, at tick 0, every `every` ticks
/// and at `ticks`, as `(tick, outcome)` in tick order (14.5 fan charts). Reading changes no
/// state, so the members' state hashes are those of [`run_pair`].
pub fn run_pair_path<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    logs: (&[Edit], &[Edit]),
    seeds: &[u64],
    (ticks, every): (u32, u32),
    outcome: impl Fn(&EconWorld) -> T,
) -> Result<Pair<Vec<(u32, T)>>, MemberError> {
    let every = every.max(1);
    run_pair_reading(
        inputs,
        base,
        priors,
        logs,
        seeds,
        ticks,
        |t| t % every == 0 || t == ticks,
        outcome,
    )
}

/// [`run_pair`] to the last of `reads` with each member's outcome read at every tick of
/// `reads`, as `(tick, outcome)` in tick order (the settled horizon's checkpoints, ADR 0606).
pub fn run_pair_at<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    logs: (&[Edit], &[Edit]),
    seeds: &[u64],
    reads: &[u32],
    outcome: impl Fn(&EconWorld) -> T,
) -> Result<Pair<Vec<(u32, T)>>, MemberError> {
    let ticks = reads.iter().copied().max().unwrap_or(0);
    run_pair_reading(
        inputs,
        base,
        priors,
        logs,
        seeds,
        ticks,
        |t| reads.contains(&t),
        outcome,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_pair_reading<T>(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    (baseline_log, branch_log): (&[Edit], &[Edit]),
    seeds: &[u64],
    ticks: u32,
    read: impl Fn(u32) -> bool,
    outcome: impl Fn(&EconWorld) -> T,
) -> Result<Pair<Vec<(u32, T)>>, MemberError> {
    measure_limits(inputs, base, priors, seeds);
    let go = |log: &[Edit]| {
        seeds
            .iter()
            .map(|&seed| {
                let edits = member_edits(Seed(seed), priors);
                let mut path = Vec::new();
                let sim = run_world_observed(
                    inputs,
                    base,
                    (seed, &edits),
                    log,
                    ticks,
                    |_| (),
                    |s| {
                        if read(s.tick()) {
                            path.push((s.tick(), outcome(s.world())));
                        }
                    },
                )?;
                Ok(Member {
                    seed,
                    edits,
                    state_hash: sim.state_hash(),
                    outcome: path,
                })
            })
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(Pair {
        baseline: go(baseline_log)?,
        branch: go(branch_log)?,
    })
}

/// The effect of one branch on one outcome for one member, split over the channels by Shapley
/// value (14.7, ADR 0049): `v(S)` is the outcome with only the channels in `S` open (the rest
/// held at the baseline's paths) less the baseline's, so the shares add up to
/// `total - direct`, `direct` being what the branch does with every channel shut.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelShares {
    pub total: f64,
    pub direct: f64,
    pub shares: Vec<(Channel, f64)>,
}

pub const CHANNELS: [Channel; 3] = [Channel::Prices, Channel::Wages, Channel::TradeShares];

pub fn channel_shares(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    (baseline_log, branch_log): (&[Edit], &[Edit]),
    seed: u64,
    ticks: u32,
    outcomes: impl Fn(&EconWorld) -> Vec<f64>,
) -> Result<Vec<ChannelShares>, MemberError> {
    let draws = member_edits(Seed(seed), priors);
    let mut baseline = run_world(inputs, base, (seed, &draws), baseline_log, ticks, |w| {
        w.scratch.channels.record_from(0);
    })?;
    let reference = outcomes(baseline.world());
    let path = Arc::new(
        baseline
            .world_mut()
            .scratch
            .channels
            .take_record()
            .expect("recording was set up"),
    );
    let values = (0..1u32 << CHANNELS.len())
        .map(|open| {
            let shut: Vec<Channel> = CHANNELS
                .iter()
                .enumerate()
                .filter(|(i, _)| open >> i & 1 == 0)
                .map(|(_, &c)| c)
                .collect();
            let sim = run_world(inputs, base, (seed, &draws), branch_log, ticks, |w| {
                w.scratch.channels.shut(Arc::clone(&path), &shut);
            })?;
            let v = outcomes(sim.world());
            Ok(v.iter().zip(&reference).map(|(a, b)| a - b).collect())
        })
        .collect::<Result<Vec<Vec<f64>>, MemberError>>()?;
    Ok((0..reference.len())
        .map(|o| {
            let shapley = shapley(CHANNELS.len(), |s| values[s as usize][o], Seed(seed), 0);
            ChannelShares {
                total: values[values.len() - 1][o],
                direct: values[0][o],
                shares: CHANNELS.iter().copied().zip(shapley).collect(),
            }
        })
        .collect())
}

/// Leave-one-out effect of the edits of `log` at `own`, for member `seed`: the outcomes with the
/// whole log less the outcomes with that edit removed, one row each. The input of `blame` (14.7,
/// ADR 0116).
pub fn edit_effects(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    (log, own): (&[Edit], &[usize]),
    seed: u64,
    ticks: u32,
    outcomes: impl Fn(&EconWorld) -> Vec<f64>,
) -> Result<Vec<Vec<f64>>, MemberError> {
    let draws = member_edits(Seed(seed), priors);
    let run = |log: &[Edit]| -> Result<Vec<f64>, MemberError> {
        let sim = run_world(inputs, base, (seed, &draws), log, ticks, |_| ())?;
        Ok(outcomes(sim.world()))
    };
    let full = run(log)?;
    own.iter()
        .map(|&i| {
            let without: Vec<Edit> = log
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, e)| e.clone())
                .collect();
            let v = run(&without)?;
            Ok(full.iter().zip(&v).map(|(a, b)| a - b).collect())
        })
        .collect()
}

/// The declared outcomes read from a final world, by name.
pub fn outcomes(w: &EconWorld) -> Vec<(&'static str, f64)> {
    let n = w.wage.len() as f64;
    let values = [w.world_price_index(), w.wage.iter().sum::<f64>() / n];
    OUTCOME_NAMES.into_iter().zip(values).collect()
}

pub const OUTCOME_NAMES: [&str; 2] = ["world_price_index", "mean_wage"];

/// The declared per-province outcomes read from a final world, by name: the fields of the
/// `masks` table.
pub fn province_outcomes(w: &EconWorld) -> Vec<(&'static str, Vec<f64>)> {
    vec![("wage", w.wage.clone())]
}

/// The tonne-km per sea zone over the last 12 ticks (ADR 0654), the input of the shipping
/// density observable, zero in every zone before a tick is recorded; empty where the network
/// has no sea paths.
pub fn sea_tonne_km(w: &EconWorld) -> Vec<f64> {
    let Some(paths) = &w.inputs().network.sea_paths else {
        return Vec::new();
    };
    let mut out = w.scratch.flows.sea_tonne_km();
    out.resize(paths.base.zones(), 0.0);
    out
}

#[cfg(test)]
mod tests {
    use ceteris_run::ensemble::Prior;
    use ceteris_run::{EditKind, EditSource};

    use super::*;
    use crate::fixture::small_world;
    use ceteris_run::EditOp;

    fn priors() -> Vec<ParamPrior> {
        vec![
            ParamPrior {
                id: 1,
                target: "trade.kappa1".into(),
                prior: Prior::LogUniform { lo: 0.05, hi: 0.5 },
            },
            ParamPrior {
                id: 3,
                target: "econ.kappa_w".into(),
                prior: Prior::Uniform { lo: 0.05, hi: 0.5 },
            },
        ]
    }

    fn base() -> (EconParams, TradeParams) {
        (EconParams::default(), TradeParams::default())
    }

    /// ADR 0241: a member whose step would read the observed transfer path, a table keyed by
    /// calendar date, fails before its first step; the same inputs under the default fixed 2000
    /// shares run, and the check passes at t0.
    #[test]
    fn a_member_reading_a_date_keyed_table_after_t0_fails() {
        use crate::inputs::TRANSFER_YEARS;
        use crate::params::Transfers;
        use crate::systems::check_calendar_blind;
        use ceteris_core::rows::Rows;

        let mut inp = small_world();
        let n = inp.n_countries();
        inp.countries.transfer = vec![0.01; n];
        inp.countries.transfer_path =
            Rows::from_rows(TRANSFER_YEARS, (0..n).map(|_| vec![0.01; TRANSFER_YEARS]));
        let inputs = Arc::new(inp);
        let lab = EconParams {
            transfers: Transfers::ObservedPath,
            ..EconParams::default()
        };
        let err = run_member(
            &inputs,
            &(lab.clone(), TradeParams::default()),
            &priors(),
            &[],
            0,
            2,
            |_| (),
        )
        .unwrap_err();
        assert!(
            matches!(
                &err,
                MemberError::Calendar(ReplayError::CalendarRead { table, tick: 1 })
                    if table == "transfer_path"
            ),
            "{err:?}"
        );
        assert_eq!(check_calendar_blind(&inputs, &lab, 0), Ok(()));
        run_member(&inputs, &base(), &priors(), &[], 0, 2, |_| ()).unwrap();

        // all-zero shares open no transfer account, so the path is never read
        let mut zero = (*inputs).clone();
        zero.countries.transfer = vec![0.0; n];
        zero.countries.transfer_path =
            Rows::from_rows(TRANSFER_YEARS, (0..n).map(|_| vec![0.0; TRANSFER_YEARS]));
        let zero = Arc::new(zero);
        run_member(
            &zero,
            &(lab, TradeParams::default()),
            &priors(),
            &[],
            0,
            2,
            |_| (),
        )
        .unwrap();
    }

    #[test]
    fn member_k_equals_a_lone_run_with_its_draws() {
        let inputs = Arc::new(small_world());
        let members = run(&inputs, &base(), &priors(), &[], 0..3, 8, |_| ()).unwrap();
        for m in &members {
            let (p, t) = member_params(&base(), &m.edits).unwrap();
            let mut lone = EconWorld::sim(Arc::clone(&inputs), p, t);
            lone.run_until(8).unwrap();
            assert_eq!(m.state_hash, lone.state_hash(), "member {}", m.seed);
        }
        assert_ne!(members[0].state_hash, members[1].state_hash);
    }

    /// Sea paths need the crossings and the domestic legs in origin order, as the pack gives
    /// them (ADR 0655).
    fn legs_in_origin_order(net: &mut ceteris_trade::Network) {
        net.crossings.sort_by_key(|l| l.from);
        net.domestic.sort_by_key(|l| l.from);
        if let Some(b) = &mut net.bulk {
            b.crossings.sort_by_key(|l| l.from);
            b.domestic.sort_by_key(|l| l.from);
        }
        if let Some(gl) = &mut net.good_legs {
            gl.sets.iter_mut().for_each(|s| {
                s.crossings.sort_by_key(|l| l.from);
                s.domestic.sort_by_key(|l| l.from);
            });
        }
    }

    /// Sea legs giving leg i of each list `(i % zones, 1 + i)` km.
    fn sea_legs(net: &ceteris_trade::Network, zones: u32) -> ceteris_trade::SeaLegs {
        let by_zone = |n: usize| {
            let per_leg: Vec<Vec<(u32, f64)>> = (0..n)
                .map(|i| vec![((i as u32) % zones, 1.0 + i as f64)])
                .collect();
            Arc::new(ceteris_trade::ZoneKm::from_legs(&per_leg, zones))
        };
        ceteris_trade::SeaLegs {
            crossings: by_zone(net.crossings.len()),
            domestic: by_zone(net.domestic.len()),
        }
    }

    /// Folding the bulk legs into route taus drops the sea paths with them, so the folded
    /// network still builds a kernel (ADR 0655).
    #[test]
    fn folding_bulk_legs_drops_the_sea_paths() {
        let mut inputs = small_world();
        let net = &mut inputs.network;
        assert!(net.bulk.is_some(), "small_world has bulk legs");
        legs_in_origin_order(net);
        let legs = sea_legs(net, 1);
        net.sea_paths = Some(ceteris_trade::SeaPaths {
            bulk: Some(legs.clone()),
            base: legs,
        });
        let trade = base().1;
        let build = |i: &EconInputs, t: &TradeParams| {
            ceteris_trade::Kernel::build(&i.network, &i.weight, &i.wedges, t)
        };
        build(&inputs, &trade);
        inputs.fold_bulk_into_route_taus(&trade);
        assert!(inputs.network.sea_paths.is_none());
        // the folded world runs with the bulk freight rate off
        build(&inputs, &trade.bulk_off());
    }

    /// ADR 0654, RFC 0524: the window's tonne-km per sea zone are each tick's leg units times
    /// the good's tonnes per unit times the leg's kilometres in the zone, summed over goods,
    /// the crossings, the domestic legs and the recorded ticks; a domestic leg's units are its
    /// value at the origin's price. The state is that of a run without sea paths.
    #[test]
    fn sea_tonne_km_sums_leg_tonnes_over_their_zone_kilometres() {
        let mut inputs = small_world();
        legs_in_origin_order(&mut inputs.network);
        let plain = Arc::new(inputs.clone());
        let net = &mut inputs.network;
        // the bulk legs' paths, where there are any, are given the same kilometres
        let legs = sea_legs(net, 3);
        net.sea_paths = Some(ceteris_trade::SeaPaths {
            bulk: net.bulk.as_ref().map(|_| legs.clone()),
            base: legs.clone(),
        });
        let inputs = Arc::new(inputs);
        let (p, t) = base();
        let mut sim = EconWorld::sim(Arc::clone(&inputs), p.clone(), t.clone());
        let mut lone = EconWorld::sim(plain, p, t);
        assert_eq!(sea_tonne_km(sim.world()), vec![0.0; 3]);
        assert!(sea_tonne_km(lone.world()).is_empty());
        let origin: Vec<usize> = inputs
            .network
            .domestic
            .iter()
            .map(|l| l.from as usize)
            .collect();
        let mut want = vec![0.0; 3];
        let mut domestic_seen = false;
        for _ in 0..3 {
            sim.step().unwrap();
            lone.step().unwrap();
            let w = sim.world();
            let (sourced, columns) = (&w.scratch.sourced, &w.scratch.columns);
            let mut tick = [0.0; 3];
            // the base legs' goods, then the bulk legs' (ADR 0247), each leg summed over goods
            // first, each zone over its crossings then its domestic legs
            for list in [false, true] {
                let on = |g: usize| {
                    let bulk = inputs.network.bulk.as_ref();
                    bulk.is_some_and(|b| b.classes[usize::from(base().1.freight_class[g])]) == list
                };
                let goods: Vec<usize> = (0..sourced.len()).filter(|&g| on(g)).collect();
                let crossing: Vec<f64> = (0..legs.crossings.legs as usize)
                    .map(|i| {
                        let mut t = 0.0;
                        for &g in &goods {
                            t += sourced[g].crossing_units[i] * inputs.weight[g];
                        }
                        t
                    })
                    .collect();
                let domestic: Vec<f64> = (0..legs.domestic.legs as usize)
                    .map(|j| {
                        let mut t = 0.0;
                        for &g in &goods {
                            let v = sourced[g].domestic_value[j];
                            if v != 0.0 {
                                t += v / columns[g].price[origin[j]] * inputs.weight[g];
                            }
                        }
                        t
                    })
                    .collect();
                domestic_seen |= domestic.iter().any(|&t| t > 0.0);
                for (z, s) in tick.iter_mut().enumerate() {
                    for (i, km) in legs.crossings.of(z) {
                        *s += crossing[i as usize] * km;
                    }
                    for (j, km) in legs.domestic.of(z) {
                        *s += domestic[j as usize] * km;
                    }
                }
            }
            for (s, y) in want.iter_mut().zip(tick) {
                *s += y;
            }
        }
        assert!(domestic_seen, "no domestic leg carried anything");
        let got = sea_tonne_km(sim.world());
        assert!(got.iter().all(|&x| x > 0.0), "{got:?}");
        assert_eq!(got, want);
        assert_eq!(sim.state_hash(), lone.state_hash());
    }

    #[test]
    fn same_seed_gives_the_same_member_and_no_draws_give_identical_members() {
        let inputs = Arc::new(small_world());
        let a = run_member(&inputs, &base(), &priors(), &[], 5, 6, |_| ()).unwrap();
        let b = run_member(&inputs, &base(), &priors(), &[], 5, 6, |_| ()).unwrap();
        assert_eq!(a.state_hash, b.state_hash);
        let none = run(&inputs, &base(), &[], &[], 0..3, 6, |_| ()).unwrap();
        assert_eq!(none[0].state_hash, none[1].state_hash);
        assert_eq!(none[1].state_hash, none[2].state_hash);
    }

    fn edit(tick: u32, kind: EditKind, target: &str, value: f64) -> Edit {
        Edit {
            tick,
            source: EditSource::User,
            god: false,
            kind,
            target: target.into(),
            value,
            op: EditOp::Set,
            query: None,
        }
    }

    #[test]
    fn pair_shares_draws_and_null_branch_equals_baseline() {
        let inputs = Arc::new(small_world());
        let pair = run_pair(
            &inputs,
            &base(),
            &priors(),
            (&[], &[]),
            &[0, 1, 2],
            6,
            |w| w.world_price_index(),
        )
        .unwrap();
        for (a, b) in pair.baseline.iter().zip(&pair.branch) {
            assert_eq!(a.edits, b.edits);
            assert_eq!(a.state_hash, b.state_hash);
            assert_eq!(a.outcome, b.outcome);
        }
    }

    #[test]
    fn a_path_ends_on_the_pair_outcome_with_the_same_hashes() {
        let inputs = Arc::new(small_world());
        let log = tariff_log();
        let price = |w: &EconWorld| w.world_price_index();
        let pair = run_pair(&inputs, &base(), &priors(), (&[], &log), &[0, 1], 7, price).unwrap();
        let path = run_pair_path(
            &inputs,
            &base(),
            &priors(),
            (&[], &log),
            &[0, 1],
            (7, 3),
            price,
        )
        .unwrap();
        for (a, b) in [
            (&pair.baseline, &path.baseline),
            (&pair.branch, &path.branch),
        ] {
            for (m, p) in a.iter().zip(b) {
                assert_eq!(m.state_hash, p.state_hash);
                let ticks: Vec<u32> = p.outcome.iter().map(|o| o.0).collect();
                assert_eq!(ticks, [0, 3, 6, 7]);
                assert_eq!(p.outcome.last().unwrap().1, m.outcome);
            }
        }
    }

    #[test]
    fn a_param_edit_moves_every_member_off_its_baseline() {
        let inputs = Arc::new(small_world());
        let log = [edit(3, EditKind::Param, "econ.kappa_w", 0.4)];
        let pair = run_pair(&inputs, &base(), &priors(), (&[], &log), &[0, 1], 8, |_| ()).unwrap();
        for (a, b) in pair.baseline.iter().zip(&pair.branch) {
            assert_ne!(a.state_hash, b.state_hash, "member {}", a.seed);
        }
    }

    #[test]
    fn crn_intervals_tighter_than_independent_on_fixture() {
        use ceteris_run::effects::effect;

        let inputs = Arc::new(small_world());
        let log = [edit(3, EditKind::Policy, "tariff.0.1.0", 0.25)];
        let k = 8;
        let seeds: Vec<u64> = (0..k).collect();
        let run_all = |log: &[Edit], seeds: &[u64]| {
            run(
                &inputs,
                &base(),
                &priors(),
                log,
                seeds.iter().copied(),
                10,
                outcomes,
            )
            .unwrap()
        };
        let baseline = run_all(&[], &seeds);
        let crn = run_all(&log, &seeds);
        let indep = run_all(&log, &(k..2 * k).collect::<Vec<_>>());
        let col = |m: &[Member<Vec<(&'static str, f64)>>], i: usize| -> Vec<f64> {
            m.iter().map(|m| m.outcome[i].1).collect()
        };
        for i in 0..2 {
            let width = |m| {
                let e = effect(&col(m, i), &col(&baseline, i), Seed(7)).interval;
                e.hi - e.lo
            };
            let (c, d) = (width(&crn), width(&indep));
            assert!(
                c < d,
                "outcome {i}: crn {c} not tighter than independent {d}"
            );
        }
    }

    fn tariff_log() -> [Edit; 1] {
        [edit(3, EditKind::Policy, "tariff.0.1.0", 0.25)]
    }

    #[test]
    fn recording_changes_no_hash() {
        let inputs = Arc::new(small_world());
        let plain = run_member(&inputs, &base(), &priors(), &[], 2, 8, |_| ()).unwrap();
        let (p, t) = member_params(&base(), &plain.edits).unwrap();
        let mut sim = EconWorld::sim(Arc::clone(&inputs), p, t);
        sim.world_mut().scratch.channels.record_from(0);
        sim.run_until(8).unwrap();
        assert_eq!(sim.state_hash(), plain.state_hash);
        let path = sim.world_mut().scratch.channels.take_record().unwrap();
        assert_eq!((path.wage.len(), path.price.len()), (8, 8));
    }

    #[test]
    fn shutting_every_channel_gives_zero_effect_on_prices_and_wages() {
        let inputs = Arc::new(small_world());
        let go = |log: &[Edit], shut: Option<Arc<crate::channels::Path>>| {
            let draws = member_edits(Seed(1), &priors());
            run_world(&inputs, &base(), (1, &draws), log, 8, |w| match &shut {
                Some(p) => w.scratch.channels.shut(Arc::clone(p), &CHANNELS),
                None => w.scratch.channels.record_from(0),
            })
            .unwrap()
        };
        let mut baseline = go(&[], None);
        let path = Arc::new(baseline.world_mut().scratch.channels.take_record().unwrap());
        let open = go(&tariff_log(), None);
        let shut = go(&tariff_log(), Some(Arc::clone(&path)));
        assert_ne!(open.world().wage, baseline.world().wage);
        assert_eq!(shut.world().wage, baseline.world().wage);
        assert_eq!(shut.world().markets.price, baseline.world().markets.price);
    }

    #[test]
    fn null_branch_with_channels_shut_equals_baseline() {
        let inputs = Arc::new(small_world());
        let draws = member_edits(Seed(1), &priors());
        let mut baseline = run_world(&inputs, &base(), (1, &draws), &[], 8, |w| {
            w.scratch.channels.record_from(0);
        })
        .unwrap();
        let path = Arc::new(baseline.world_mut().scratch.channels.take_record().unwrap());
        let replay = run_world(&inputs, &base(), (1, &draws), &[], 8, |w| {
            w.scratch.channels.shut(Arc::clone(&path), &CHANNELS);
        })
        .unwrap();
        assert_eq!(replay.state_hash(), baseline.state_hash());
    }

    #[test]
    fn channel_shares_sum_to_total_less_direct() {
        let inputs = Arc::new(small_world());
        let s = channel_shares(
            &inputs,
            &base(),
            &priors(),
            (&[], &tariff_log()),
            1,
            10,
            |w| vec![w.world_price_index()],
        )
        .unwrap()
        .remove(0);
        let sum: f64 = s.shares.iter().map(|(_, v)| v).sum();
        assert!((sum - (s.total - s.direct)).abs() <= 1e-12 * s.total.abs().max(1.0));
        assert_ne!(s.total, 0.0);
    }

    #[test]
    fn blame_ranks_planted_edit_first() {
        use ceteris_run::attribution::blame;

        let inputs = Arc::new(small_world());
        let log = [
            edit(2, EditKind::Param, "econ.kappa_w", 0.2501),
            edit(3, EditKind::Policy, "tariff.0.1.0", 0.4),
        ];
        let rows = edit_effects(&inputs, &base(), &priors(), (&log, &[0, 1]), 1, 10, |w| {
            vec![w.world_price_index()]
        })
        .unwrap();
        let effects: Vec<f64> = rows.iter().map(|r| r[0]).collect();
        assert_eq!(blame(&effects)[0], 1, "{effects:?}");
    }

    #[test]
    fn zero_rate_hazards_leave_hashes_unchanged() {
        use ceteris_run::commitments::{Commitment, Commitments};

        let inputs = Arc::new(small_world());
        let template = edit(0, EditKind::Policy, "tariff.0.1.0", 0.25);
        let log_of = |rate: f64| {
            let mut t = Commitments::default();
            let c = Commitment {
                id: 1,
                offset: 4,
                edit: template.clone(),
                rate,
            };
            t.add(c).unwrap();
            (0..10).flat_map(|k| t.due(Seed(3), k)).collect::<Vec<_>>()
        };
        let hash = |log: &[Edit]| {
            run_member(&inputs, &base(), &priors(), log, 2, 10, |_| ())
                .unwrap()
                .state_hash
        };
        let by_user = [edit(4, EditKind::Policy, "tariff.0.1.0", 0.25)];
        assert_eq!(hash(&log_of(0.0)), hash(&by_user));
        assert_eq!(
            hash(&log_of(1.0)),
            hash(&[]),
            "a cancelled commitment changes nothing"
        );
        assert_ne!(hash(&by_user), hash(&[]));
    }

    #[test]
    fn shut_trade_shares_hold_the_kernel_at_the_baseline() {
        let inputs = Arc::new(small_world());
        let draws = member_edits(Seed(1), &priors());
        let go = |shut: &[Channel]| {
            let path = Arc::new(crate::channels::Path::default());
            run_world(&inputs, &base(), (1, &draws), &tariff_log(), 8, |w| {
                w.scratch.channels.shut(Arc::clone(&path), shut);
            })
            .unwrap()
        };
        let baseline = run_world(&inputs, &base(), (1, &draws), &[], 8, |_| ()).unwrap();
        let held = go(&[Channel::TradeShares]);
        let open = go(&[]);
        assert_eq!(
            held.world().target.crossing_k(),
            baseline.world().target.crossing_k()
        );
        assert_ne!(
            open.world().target.crossing_k(),
            baseline.world().target.crossing_k()
        );
    }
}
