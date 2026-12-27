//! Coupled-block spectral radius of a calibrated pack at the run's own parameters (#910): each
//! cell at the gain a run gives it (kappa1_cell = min(price gain, m L_cell), L_cell the
//! calibration's block limit at the default parameters, ADR 0267), the block at the run's eta,
//! kappa_w and delta_w. Reads points from `identification growth` output and prints, per point,
//! the largest radius over the pack's blocks beside the growth the run measured.
//!
//! cargo run --release -p ceteris-calibrate --example block_region -- PACK GROWTH_OUTPUT|kappa_w

use std::path::PathBuf;

use ceteris_calibrate::steady::calibrate;
use ceteris_calibrate::{block, border, export_pack, write};
use ceteris_econ::EconParams;
use ceteris_reference::io;
use ceteris_reference::model::Model;
use ceteris_trade::TradeParams;
use rayon::prelude::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let pack = PathBuf::from(args.next().expect("pack directory"));
    let points = args
        .next()
        .expect("growth output, or kappa_w for the limit scan");
    let tmp = tempfile::tempdir().expect("temporary directory");
    export_pack(
        &pack,
        tmp.path(),
        ceteris_calibrate::StorageMode::Off,
        ceteris_geo::graph::PathChoice::Freight,
    )
    .expect("export");
    let inp = io::load(tmp.path()).expect("inputs");
    let nu = write::read_border_nu(&pack, inp.n_goods()).expect("border friction");
    let inp = border::at_border_nu(&inp, &nu).expect("border friction");
    let u_star = write::read_u_star(&pack).expect("u*");
    let s = calibrate(&inp, &u_star, &mut |_: &str| {}).expect("steady state");
    let m = Model::physical(&inp).expect("model");
    let src = m.sourcing(&s.price);
    let s_l = inp.ent_s_l();
    let n_p = inp.n_provinces();
    let base = TradeParams::default();
    if points == "kappa_w" {
        // the first kappa_w at which some block leaves, other parameters at their defaults
        let params = |k: f64| EconParams {
            kappa_w: k,
            ..EconParams::default()
        };
        let stable = |k: f64| {
            let p = params(k);
            block::blocks(&m, &src, &s, &s_l, &p, &base)
                .par_iter()
                .all(|(_, b)| b.spectral_radius(1.0, p.eta) <= 1.0 + block::TOLERANCE)
        };
        let (mut lo, mut hi) = (EconParams::default().kappa_w, 0.5);
        assert!(stable(lo) && !stable(hi));
        for _ in 0..10 {
            let mid = 0.5 * (lo + hi);
            if stable(mid) { lo = mid } else { hi = mid }
        }
        println!("kappa_w limit at the other defaults: between {lo:.4} and {hi:.4}");
        return;
    }
    let points = std::fs::read_to_string(points).expect("read");

    for line in points.lines().filter(|l| l.starts_with("kappa1")) {
        let growth: f64 = line.split_whitespace().nth(5).unwrap().parse().unwrap();
        let x: Vec<f64> = line[line.find('[').unwrap() + 1..line.find(']').unwrap()]
            .split(',')
            .map(|v| v.trim().parse().unwrap())
            .collect();
        let params = EconParams {
            kappa_w: x[2],
            delta_w: x[3],
            eta: x[4],
            ..EconParams::default()
        };
        let trade = TradeParams {
            kappa1: libm::exp(x[0]),
            ..base.clone()
        };
        let blocks = block::blocks(&m, &src, &s, &s_l, &params, &trade);
        let radius = |share_limit: bool| {
            blocks
                .par_iter()
                .map(|(cells, b)| {
                    let mut b = b.clone();
                    if share_limit {
                        for (g, &j) in b.gain.iter_mut().zip(cells) {
                            let limit = s.block_limit[0][(j % n_p, j / n_p)];
                            *g = g.min(trade.gain_share * limit);
                        }
                    }
                    b.spectral_radius(1.0, params.eta)
                })
                .collect::<Vec<f64>>()
                .into_iter()
                .fold(0.0, f64::max)
        };
        let wage = blocks
            .iter()
            .map(|(_, b)| {
                (0..b.provinces.len())
                    .map(|p| {
                        let (num, den) = b
                            .enterprises
                            .iter()
                            .filter(|e| e.province == p)
                            .fold((0.0, 0.0), |(n, d), e| (n + e.labour * e.wage, d + 1.0));
                        if den > 0.0 { num } else { 0.0 }
                    })
                    .fold(0.0, f64::max)
            })
            .fold(0.0, f64::max);
        println!(
            "growth {growth:9.3e} kappa_w {:.3} delta_w {:.3} eta {:.3} kappa1 {:.3} | radius at run gains {:.4} uncapped {:.4} | max sum L beta {wage:.3}, 2 / it {:.3}",
            x[2],
            x[3],
            x[4],
            trade.kappa1,
            radius(true),
            radius(false),
            2.0 / wage
        );
    }
}
