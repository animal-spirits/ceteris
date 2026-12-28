//! What not working is worth moves with what work pays (RFC 0661). With `section.outside_option` on, the floor of the wage
//! (RFC 0428) in every province of a country falls and rises with the country's real wage at [`ELASTICITY`], as the value of
//! not working does in the data (Chodorow-Reich and Karabarbounis 2016).

use ceteris_core::real::Real;

use crate::systems::NON_EMPLOYMENT_VALUE;
use crate::world::EconWorld;

/// P302, the elasticity of the value of not working to what work makes: the least that Chodorow-Reich and Karabarbounis find.
pub const ELASTICITY: f64 = 0.8;

/// Per country, what multiplies the floors of its provinces: its mean real wage of last month over that of the base grown with
/// productivity, `productivity`, to the power [`ELASTICITY`]. Provinces count by the labour they supply, and `index` holds the
/// consumer prices that the floor reads.
pub fn scales<T: Real>(
    w: &EconWorld<T>,
    index: &[T],
    productivity: impl Fn(usize) -> f64,
) -> Vec<f64> {
    let (inp, lay) = (&*w.inputs, &*w.layout);
    let ng = inp.n_goods();
    let mut sums = vec![[0.0f64; 2]; inp.n_countries()];
    for (i, wage) in w.wage.iter().enumerate() {
        let (c, row) = (inp.country_of(i), i * ng..(i + 1) * ng);
        let (num, den) = (lay.index_weights[row.clone()].iter().zip(&index[row]))
            .filter(|(_, p)| p.is_finite())
            .fold((0.0, 0.0), |(n, d), (a, p)| (n + a * p.value(), d + a));
        let base = lay.wage_floor[i] / NON_EMPLOYMENT_VALUE * productivity(c) * num / den;
        let supply = w.people.supply[i].value();
        if base > 0.0 && base.is_finite() {
            sums[c][0] += supply * wage.value() / base;
            sums[c][1] += supply;
        }
    }
    sums.iter()
        .map(|&[pay, supply]| {
            if supply > 0.0 {
                libm::pow(pay / supply, ELASTICITY)
            } else {
                1.0
            }
        })
        .collect()
}
