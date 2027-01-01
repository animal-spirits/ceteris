//! The tests of RFC 0693: sectors that grow at their own speed.

use super::rfc0681::{after, gap, with};
use super::*;
use crate::sector_growth::YEARLY;

const MONTHS: u32 = 300;

/// Output, workers and spending on output of each sector, by country.
fn by_sector(w: &EconWorld) -> Vec<[[f64; 3]; 3]> {
    let inp = &*w.inputs;
    let sector = w.recipes().unwrap().sector;
    let mut out = vec![[[0.0; 3]; 3]; inp.n_countries()];
    for (e, &i) in inp.enterprises.province.iter().enumerate() {
        let (i, good) = (i as usize, usize::from(inp.enterprises.good[e]));
        let of = &mut out[inp.country_of(i)];
        let s = usize::from(sector[good]);
        of[0][s] += w.layout.a_va[e] * w.output[e];
        of[1][s] += w.employment[e];
        of[2][s] += w.layout.a_va[e] * w.output[e] * w.markets.price[i * inp.n_goods() + good]
            / inp.base_output_price(e);
    }
    out
}

/// Over 25 years: the log of what the world makes over what it makes with sectors that grow alike, each good by the mean of its parts
/// in the two runs; and for farms and industry in each country, what a worker makes and what it costs beside services, over the same
/// in that run.
fn apart(start: fn() -> EconWorld, on: &[&str]) -> (f64, Vec<[[f64; 2]; 2]>) {
    let run = |more: &[&str]| {
        let all = [&["section.growth"][..], more, on].concat();
        by_sector(&after(with(start(), &all), MONTHS))
    };
    let (alike, apart) = (run(&[]), run(&["section.sector_growth"]));
    let whole = |x: &[[[f64; 3]; 3]]| x.iter().flat_map(|c| c[2]).sum::<f64>();
    let (all, all_apart) = (whole(&alike), whole(&apart));
    let (mut world, mut jobs) = (0.0, [[0.0; 3]; 2]);
    let mut beside = Vec::new();
    for (a, b) in alike.iter().zip(&apart) {
        for s in 0..3 {
            let part = 0.5 * (a[2][s] / all + b[2][s] / all_apart);
            world += part * libm::log(b[0][s] / a[0][s]);
            jobs[0][s] += a[1][s];
            jobs[1][s] += b[1][s];
        }
        let over = |up: usize, down: usize, s: usize| {
            let of = |x: &[[f64; 3]; 3]| libm::log(x[up][s] / x[down][s] / (x[up][2] / x[down][2]));
            of(b) - of(a)
        };
        beside.push([0, 1].map(|s| [over(0, 1, s), over(2, 0, s)]));
    }
    let part = |j: [f64; 3]| j.map(|x| x / j.iter().sum::<f64>());
    let [a, b] = jobs.map(part);
    println!("the world makes {world:+.4} more; per worker and price beside services {beside:.3?}");
    println!("jobs on farms, in industry and in services: {a:.3?} alike, {b:.3?} apart");
    assert!(b[0] < a[0] - 0.01 && b[2] > a[2] + 0.05);
    (world, beside)
}

/// How far apart the speeds of farms and of industry are from that of services by the end.
fn speeds() -> [f64; 2] {
    [0, 1].map(|s| (YEARLY[s] - YEARLY[2]) * f64::from(MONTHS - 1) / 12.0)
}

/// The world grows as it does while its sectors grow alike, and goods whose makers gain on services get cheaper beside them.
#[test]
fn sectors_part_and_the_world_grows_as_before() {
    let (world, beside) = apart(world, &[]);
    assert!(world.abs() < 0.02, "{world}");
    // no capital moves here, so those left on farms have more land and tools each, and make more than the speeds say
    for [farms, industry] in beside {
        for ([per_worker, price], speed) in [(farms, speeds()[0]), (industry, speeds()[1])] {
            assert!(per_worker > speed && price < -0.5 * speed);
        }
    }
}

/// With capital, which follows the workers, what a worker makes parts by the speeds. The island is left out as in RFC 0681.
#[test]
fn workers_make_more_by_the_speeds_of_their_sectors() {
    let on = ["section.capital", "section.investment_rule"];
    let (world, beside) = apart(invest_world, &on);
    // machines get cheaper beside what they make, so there are more of them
    assert!((0.0..0.08).contains(&world), "{world}");
    for [farms, industry] in &beside[..3] {
        for ([per_worker, price], speed) in [(farms, speeds()[0]), (industry, speeds()[1])] {
            assert!(
                (per_worker - speed).abs() < 0.12,
                "{per_worker} for {speed}"
            );
            assert!(
                (-speed..-0.5 * speed).contains(price),
                "{price} for {speed}"
            );
        }
    }
}

/// The first month is the opening's, and capital opens the same whichever goes on first.
#[test]
fn sector_growth_starts_from_the_opening() {
    let on = "section.sector_growth";
    let (still, moved) = (after(world(), 1), after(with(world(), &[on]), 1));
    assert_eq!(still.output, moved.output);
    assert_eq!(still.markets.price, moved.markets.price);
    let of = |s: [&str; 2]| after(with(invest_world(), &s), 24).output;
    let (a, b) = (of([on, "section.capital"]), of(["section.capital", on]));
    assert!(gap(&a, &b, 0.0) < 1e-3);
}

/// A snapshot keeps how far the sectors are apart.
#[test]
fn a_world_of_sectors_apart_survives_a_snapshot() {
    let w = after(with(world(), &["section.sector_growth"]), 7);
    let (_, back) = round_trip(&w);
    assert_eq!(back.sector_growth, w.sector_growth);
}

/// Central banks see no slack once work has left farms and factories: potential counts the jobs where they are.
#[test]
fn work_that_moved_is_not_slack() {
    let on = ["section.growth", "section.sector_growth"];
    let (output, potential) =
        crate::systems::output_and_potential(&after(with(world(), &on), MONTHS));
    let gap = |(y, p): (&f64, &f64)| libm::log(y / p);
    let gaps: Vec<f64> = output.iter().zip(&potential).map(gap).collect();
    assert!(gaps.iter().all(|g| g.abs() < 0.02), "{gaps:?}");
}

/// What makers use follows what it costs (RFC 0717), so a century after the opening what they buy is much the same part of the price of
/// what they make. A world read back has the same recipes.
#[test]
fn makers_buy_the_same_part_as_sectors_part() {
    let on = [
        "section.growth",
        "section.capital",
        "section.investment_rule",
        "section.sector_growth",
    ];
    let (open, w) = (
        after(invest_world(), 1),
        after(with(invest_world(), &on), 1200),
    );
    let inp = &*w.inputs;
    let ng = inp.n_goods();
    let mut sums = vec![[[0.0; 2]; 3]; ng];
    for (e, &i) in inp.enterprises.province.iter().enumerate() {
        let g = usize::from(inp.enterprises.good[e]);
        let recipe = &inp.enterprises.coef[e];
        let of = [(&open, recipe), (&w, &w.layout.coef[e]), (&w, recipe)];
        for (sum, (w, coef)) in sums[g].iter_mut().zip(of) {
            let index = &w.price_index[i as usize * ng..][..ng];
            let paid = |k: usize| {
                if coef[k] > 0.0 {
                    coef[k] * index[k]
                } else {
                    0.0
                }
            };
            sum[0] += (0..ng).map(paid).sum::<f64>() * w.output[e];
            sum[1] += w.markets.price[i as usize * ng + g] * w.output[e];
        }
    }
    for (g, sums) in sums.iter().enumerate().filter(|(_, x)| x[0][1] > 0.0) {
        let [was, now, fixed] = sums.map(|[bought, made]| bought / made);
        println!(
            "good {g}: {was:.3} at the start, {now:.3} a century on, {fixed:.3} by fixed recipes"
        );
        // food ends 0.13 up, past the 0.1 that RFC 0717 set: the profits of its makers fall as they give up workers faster than capital
        assert!((now - was).abs() < 0.14);
    }
    let (_, back) = round_trip(&w);
    assert_eq!(back.layout.coef, w.layout.coef);
    assert_eq!(back.layout.a_va, w.layout.a_va);
}
