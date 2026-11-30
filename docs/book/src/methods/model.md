# Model description and specifications

The design is one document split by section, under [`spec/`](https://github.com/animal-spirits/ceteris/tree/main/spec), with its front matter
in [`spec/README.md`](https://github.com/animal-spirits/ceteris/blob/main/spec/README.md). The sections a reader of the results needs first:

- [4. System architecture and simulation loop](https://github.com/animal-spirits/ceteris/blob/main/spec/04-system-architecture-and-simulation-loop.md):
  the tick, the order of systems, and what determinism means here.
- [8. Markets, price formation and trade](https://github.com/animal-spirits/ceteris/blob/main/spec/08-markets-price-formation-and-trade.md).
- [14. Counterfactual engine](https://github.com/animal-spirits/ceteris/blob/main/spec/14-counterfactual-engine.md): branches, edits, members and
  paired effects.
- [15. Calibration, estimation and validation](https://github.com/animal-spirits/ceteris/blob/main/spec/15-calibration-estimation-and-validation.md).
- [17. Degrees-of-freedom register](https://github.com/animal-spirits/ceteris/blob/main/spec/17-degrees-of-freedom-register.md): every free
  parameter, its value, source and scope.

Each module has a specification with its equations, the register IDs they use, their invariants
and the tests that check them, under [`specs/`](https://github.com/animal-spirits/ceteris/tree/main/specs): for example the economy
([`specs/econ/SPEC.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/econ/SPEC.md)), trade
([`specs/trade/SPEC.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/trade/SPEC.md)) and the workbench
([`specs/workbench/SPEC.md`](https://github.com/animal-spirits/ceteris/blob/main/specs/workbench/SPEC.md)).

Spec 15.7 asks for a model description in the ODD protocol (Overview, Design concepts, Details;
Grimm et al. 2020) so outsiders can review the model; it is written in issue #783 and joins this
part when it lands.

Every decision behind the design is a numbered row in
[`spec/rows.toml`](https://github.com/animal-spirits/ceteris/blob/main/spec/rows.toml), listed with its RFC in
[Appendix A](https://github.com/animal-spirits/ceteris/blob/main/spec/appendix-a.md).
