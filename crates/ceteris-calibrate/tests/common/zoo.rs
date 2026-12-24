//! Toy calibration shared by the zoo tests: a [`ToyWorld`]'s inputs calibrated to their steady
//! state (stages 1 to 5, as a pack), written and loaded back.

use ceteris_calibrate::{steady, write};
use ceteris_econ::toy::ToyWorld;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::export::write_inputs;
use ceteris_reference::io::{self, Inputs};
use ceteris_trade::{Kernel, TradeParams};

/// Two countries of one province, country 0 making traded good 0 and country 1 traded good 1,
/// one local good, no intermediates. A billion people per province, as the statics toys.
pub fn two_islands() -> ToyWorld {
    ToyWorld::new(2, 1, ToyWorld::goods(3, 2))
        .population(1e9)
        .tech(0, 1, 0.0)
        .tech(1, 0, 0.0)
        .io(0, 0, 0.0)
        .io(1, 1, 0.0)
        .io(2, 2, 0.0)
}

/// Two identical countries of two provinces, two traded goods and one local, own-good input
/// share `a` on the traded goods and none on the local good. A billion people per province:
/// incomes are held in money minor units, which at the builder's million (income 60 a month)
/// are 1.7e-6 of income, 1.7% of a 1% shock's welfare change. The first run used a million and
/// missed Z2 at x1.01 by 1.7% and 3.0% (identical countries, incomes one minor unit apart);
/// the pass numbers did not change.
pub fn two_countries(a: f64) -> ToyWorld {
    ToyWorld::new(2, 2, ToyWorld::goods(3, 2))
        .population(1e9)
        .io(0, 0, a)
        .io(1, 1, a)
        .io(2, 2, 0.0)
}

/// `toy` calibrated to its steady state: the inputs a pack calibration writes and loads back,
/// and the trade parameters both hold under.
pub fn calibrated(toy: &ToyWorld) -> (EconInputs, TradeParams) {
    let (econ, trade) = toy.build();
    steady_state(econ, trade)
}

/// `econ` built under `trade`, calibrated to its steady state as [`calibrated`].
pub fn steady_state(econ: EconInputs, trade: TradeParams) -> (EconInputs, TradeParams) {
    let (econ, trade, _) = steady_with_reference(econ, trade);
    (econ, trade)
}

/// [`steady_state`] and the reference model's inputs and point at the calibration.
pub fn steady_with_reference(
    mut econ: EconInputs,
    trade: TradeParams,
) -> (EconInputs, TradeParams, (Inputs, Vec<f64>)) {
    let params = EconParams::default();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::build(&econ.network, &econ.weight, &econ.wedges, &trade);
    write_inputs(dir.path(), &econ, &kernel, &params, &trade).unwrap();
    let inp = io::load(dir.path()).unwrap();
    let s = steady::calibrate(&inp, &inp.u_star.clone(), &mut |_: &str| {}).unwrap();
    let cal = dir.path().join("calibration");
    let provinces: Vec<usize> = (0..inp.n_provinces()).collect();
    write::write(&cal, &inp, &s, &provinces).unwrap();
    econ.calibrate(&cal).unwrap();
    assert!(econ.steady.is_some());
    let reference = (
        steady::reference_inputs(&inp, &s),
        steady::reference_point(&inp, &s),
    );
    (econ, trade, reference)
}
