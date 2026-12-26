//! The tests of RFC 0601: enterprises keep no stock of local goods for their investment.

use super::*;

/// The orders of the first month with investment `scale` times the stand-in's and the enterprises' stocks
/// empty, and each enterprise's need of each good for the work of that month.
fn first_month(scale: f64) -> (EconWorld, Vec<f64>) {
    let mut w = invest_world();
    w.open_capital(1, 1.0, 0.01, 0);
    for o in &mut w.capital.as_mut().unwrap().order {
        *o *= scale;
    }
    let ng = w.inputs.n_goods();
    let mut need = vec![0.0; w.inputs.n_enterprises() * ng];
    for (e, need) in need.chunks_mut(ng).enumerate() {
        w.capital.as_ref().unwrap().need(e, need);
        let account = w.layout.accounts.enterprise[e];
        for g in 0..ng {
            let held = w.ledger.goods(account, g);
            w.ledger.destroy(account, g, held);
        }
    }
    let mut sim = Sim::new(w, crate::systems::schedule(), crate::systems::SEED);
    sim.step().unwrap_or_else(|v| panic!("{v}"));
    (sim.world().clone(), need)
}

/// A unit more of a month's work raises the order of a local good by that unit, and that of a traded good
/// by the months the enterprise stocks.
#[test]
fn local_goods_are_bought_as_the_work_uses_them() {
    let ((one, n1), (two, n2)) = (first_month(1.0), first_month(2.0));
    let (ng, nt) = (one.inputs.n_goods(), one.inputs.goods.traded);
    let mut seen = [0; 2];
    for c in (0..n1.len()).filter(|&c| n1[c] > 0.0) {
        let more = two.scratch.ent_order[c] - one.scratch.ent_order[c];
        let months = more / (n2[c] - n1[c]);
        let (i, g) = (one.inputs.enterprises.province[c / ng] as usize, c % ng);
        let stocked = if g < nt {
            1.0 + crate::systems::COVER + one.scratch.lead[i * ng + g]
        } else {
            1.0
        };
        assert!(
            (months - stocked).abs() < 1e-6,
            "good {g}: {months} months, not {stocked}"
        );
        seen[usize::from(g < nt)] += 1;
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}
