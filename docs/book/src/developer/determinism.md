# Determinism rules

Determinism is the product: a state hash must not depend on the run, the thread count, the
architecture or the optimizer. Every change follows these rules (spec 4.5 and 19.4, ADR 0097).

- **Random numbers.** Philox counter-based streams only; every draw is a function of (seed, tick,
  system, entity, draw index). No global or thread-local generator.
- **Parallel float sums.** Use `ceteris_core::reduce::fixed_sum`, or write to fixed slots and
  combine in index order, or the exact accumulator of ADR 0298 where order must not matter.
  rayon's `sum`, `reduce`, `fold` and the like are banned in `clippy.toml`.
- **Collections.** No `HashMap` or `HashSet`; use `BTreeMap`, `BTreeSet` or a `Vec` indexed by
  id. Iterate entities in stable id order and break ties by id.
- **Floating point.** No fast-math, no `algebraic_*`, no implicit fused multiply-add; `mul_add`
  only where the spec says so. Transcendental functions go through the pure-Rust libm the core
  uses; `clippy.toml` bans the standard library's (tests, the reference oracle and offline
  calibration may use them). `scripts/check_golden.sh` is the portable golden gate.
- **Solvers.** An iterative solve must not warm-start from state that a snapshot does not carry.
- **Money.** Money moves are exact `i64` with largest-remainder splits; floats are never rounded
  into the ledger.
- **Hot loops.** No allocation, structure of arrays, `u32` indices. `unsafe` is forbidden except
  unchecked indexing in a crate's `hot` module under ADR 0295.

## Order of work

Every feature goes through three stages, in order (development laws):

1. **Working:** it runs end to end through the real code path, with a test that fails without it.
2. **Right:** its behaviour is checked against the spec and the accepted decisions; state hashes
   are bit-identical across runs and thread counts; goldens are green; invariants are asserted in
   tests. A pass criterion fixed before a run does not change after seeing the result.
3. **Fast:** only once Right is green, measured on a quiet host, never trading determinism or
   `f64` for speed.

The full text is in [`docs/development-laws.md`](https://github.com/animal-spirits/ceteris/blob/main/docs/development-laws.md).
