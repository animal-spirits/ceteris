//! US-China 2018 welfare sign diagnostic (docs/research/us-china-welfare-sign-2026-11-30.md):
//! USA welfare from the trade envelope (terms of trade on every partner plus tariff revenue on
//! quantity changes, Tornqvist over base and shocked flows) against `benchmark::welfare`, for the
//! RFC 0350 shock, each side alone and the US tariff halved and doubled. Report only; needs a
//! calibrated `CETERIS_PACK`, run with `--release --nocapture`.
use std::path::{Path, PathBuf};

use ceteris_calibrate::benchmark::{self, LAST};
use ceteris_calibrate::shock;
use ceteris_core::sim::Sim;
use ceteris_econ::EconWorld;
use ceteris_econ::systems::{SEED, schedule};

struct Run {
    o: benchmark::Outcome,
    pv: Vec<f64>,
    pu: Vec<f64>,
    tariff: Vec<f32>,
    group: Vec<usize>,
    nc: usize,
    ng: usize,
    nt: usize,
}

fn go(pack: &Path, text: &str) -> Run {
    let codes = benchmark::codes(pack).unwrap();
    let ng = benchmark::n_goods(pack).unwrap();
    let shocks = shock::parse(text, &codes, ng).unwrap();
    let mut sim = Sim::new(
        benchmark::world(pack, &shocks, None).unwrap(),
        schedule(),
        SEED,
    );
    sim.run_until(1200 - LAST).unwrap();
    let before = sim.world().markets.price.clone();
    sim.run_until(1200).unwrap();
    let w: &EconWorld = sim.world();
    let m = w.scratch.flows.mean();
    let inp = w.inputs();
    Run {
        o: benchmark::outcome(w, benchmark::max_dlnp(w, &before), sim.tick()),
        pv: m.pair_value.clone(),
        pu: m.pair_units.clone(),
        tariff: inp.wedges.tariff.clone(),
        group: (0..inp.goods.traded)
            .map(|g| inp.goods.tariff_group(g))
            .collect(),
        nc: inp.n_countries(),
        ng: inp.goods.n(),
        nt: inp.goods.traded,
    }
}

fn report(name: &str, b: &Run, s: &Run, c: usize, chn: usize) {
    let (nc, ng) = (b.nc, b.ng);
    let i0 = b.o.income[c];
    let w = benchmark::welfare(&b.o, &s.o)[c];
    let wp = benchmark::welfare_province(&b.o, &s.o)[c];
    let (mut tot_x, mut tot_m_chn, mut tot_m_row, mut rev_chn, mut rev_row) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut x0, mut m0chn, mut m0) = (0.0, 0.0, 0.0);
    for g in 0..b.nt {
        for j in (0..nc).filter(|&j| j != c) {
            let ex = (c * nc + j) * ng + g;
            let im = (j * nc + c) * ng + g;
            if b.pu[ex] > 0.0 && s.pu[ex] > 0.0 {
                let d = libm::log((s.pv[ex] / s.pu[ex]) / (b.pv[ex] / b.pu[ex]));
                tot_x += 0.5 * (b.pv[ex] + s.pv[ex] * libm::exp(-d)) * d;
                x0 += b.pv[ex];
            }
            if b.pu[im] > 0.0 && s.pu[im] > 0.0 {
                let p0 = b.pv[im] / b.pu[im];
                let d = libm::log((s.pv[im] / s.pu[im]) / p0);
                let t = |r: &Run| r.tariff[(c * nc + j) * 2 + r.group[g]] as f64;
                let tm = -0.5 * (b.pv[im] + s.pv[im] * libm::exp(-d)) * d;
                let rev = 0.5 * (t(b) + t(s)) * p0 * (s.pu[im] - b.pu[im]);
                m0 += b.pv[im];
                if j == chn {
                    tot_m_chn += tm;
                    rev_chn += rev;
                    m0chn += b.pv[im];
                } else {
                    tot_m_row += tm;
                    rev_row += rev;
                }
            }
        }
    }
    let pred = (tot_x + tot_m_chn + tot_m_row + rev_chn + rev_row) / i0;
    eprintln!(
        "{name}: welfare {w:e} province {wp:e} | envelope {pred:e} = exports ToT {:e} + imports-CHN ToT {:e} + imports-other ToT {:e} + revenue CHN {:e} + revenue other {:e} | X/I {:e} M/I {:e} M_CHN/I {:e} | d ln I {:e} max|dlnp| {:e}",
        tot_x / i0,
        tot_m_chn / i0,
        tot_m_row / i0,
        rev_chn / i0,
        rev_row / i0,
        x0 / i0,
        m0 / i0,
        m0chn / i0,
        libm::log(s.o.income[c] / i0),
        s.o.max_dlnp_last,
    );
}

#[test]
#[ignore = "pack-gated; needs CETERIS_PACK"]
fn us_china_envelope() {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        return;
    };
    let codes = benchmark::codes(&pack).unwrap();
    eprintln!("countries: {codes:?}");
    let usa = codes.iter().position(|c| c == "USA").unwrap();
    let chn = codes.iter().position(|c| c == "CHN").unwrap();
    let base = go(&pack, "");
    let b0 = &base.tariff;
    let mean_t: f64 = (0..base.nc)
        .filter(|&j| j != usa)
        .map(|j| b0[(usa * base.nc + j) * 2 + 1] as f64)
        .sum::<f64>()
        / (base.nc - 1) as f64;
    eprintln!(
        "USA base tariff on CHN groups {:?}, mean manufactured on others {mean_t:e}",
        &b0[(usa * base.nc + chn) * 2..][..2]
    );
    for (name, text) in [
        ("both", "tariff USA CHN -1 0.061\ntariff CHN USA -1 0.076\n"),
        ("us-only", "tariff USA CHN -1 0.061\n"),
        ("chn-only", "tariff CHN USA -1 0.076\n"),
        ("us-only-half", "tariff USA CHN -1 0.0305\n"),
        ("us-only-double", "tariff USA CHN -1 0.122\n"),
    ] {
        let s = go(&pack, text);
        report(name, &base, &s, usa, chn);
    }
}
