//! The test of RFC 0728: output net of inputs.

use super::*;

/// Net of inputs, the opening makes what its enterprises add (RFC 0728), and less by what it costs to use a tenth more fuel.
#[test]
fn output_net_of_inputs_is_value_added() {
    let mut w = world();
    let (price, paid) = (w.markets.price.clone(), w.price_index.clone());
    let ent = &w.inputs.enterprises;
    w.output = (0..ent.va0.len())
        .map(|e| ent.va0[e] / w.inputs.base_output_price(e))
        .collect();
    let ng = w.inputs.n_goods();
    let net = w.net_output(&price, &paid);
    assert!(net > 0.0);
    let fuel: f64 = (0..w.output.len())
        .map(|e| {
            let i = w.inputs.enterprises.province[e] as usize;
            w.output[e] * w.layout.coef[e][1] * paid[i * ng + 1]
        })
        .filter(|x| x.is_finite())
        .sum();
    for row in 0..w.output.len() {
        Arc::make_mut(&mut w.layout).coef[row][1] *= 1.1;
    }
    let less = net - w.net_output(&price, &paid);
    assert!((less - 0.1 * fuel).abs() < 1e-9 * net, "{less} {fuel}");
}
