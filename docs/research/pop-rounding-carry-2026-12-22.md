# Rounding the population kernel's monthly deaths and births without bias

Date: 2026-12-22
Issue: #1696 (found under #1695)

## Question

The kernel rounds each month's deaths per (province, band) to `round(sum of exact)` and splits
them over sex and education by largest remainder, and rounds each province's births once and
splits them 105 to 100 by largest remainder. Nothing is carried to the next month. Ageing
carries a residue per cell (`specs/pop/SPEC.md`, ageing). Does the monthly rounding bias the
year, and which rounding removes the bias deterministically?

## Findings

1. **The rounding is biased in expectation, not noisy.** A quantity whose monthly expectation
   stays below 0.5 rounds to 0 every month, and one between 0.5 and 1.5 rounds to 1 every month.
   The error does not average out over months because the same fraction recurs: a band of a
   small province expecting 0.3 deaths a month records none in a year where it should record
   about 3.6, and a province expecting 0.4 births a month never has a birth.
2. **It moves country crude death rates beyond ADR 0898's limit.** On the full pack of #1673,
   the kernel's 2000 CDR as a run steps it against the same year in floating point (January
   ageing in both, so the only difference is rounding; `kernel_effects`, owner-side, commit
   6e5e53f7) differs by more than 0.5 per 1000 in 40 countries: Slovenia by -1.79, Latvia
   -0.90, North Macedonia -0.70. Anguilla, the Falklands, Niue, Nauru and the Holy See record
   no deaths in 2000. The bias is largest where provinces or bands are small: small countries,
   countries cut into many small provinces, and the oldest bands everywhere.
3. **The split repeats the bias inside a band and between the sexes.** Largest remainder with
   ties to the lowest index gives one monthly birth of a small province to the male cell every
   month (its share 105/205 = 0.512 beats 0.488), so such a province has only boys. Deaths split
   over a band's eight sex and education cells go each month to the cell with the largest
   fraction, which repeats while the counts barely change.
4. **Carrying each remainder removes the bias exactly.** If every cell keeps the difference
   between its exact expectation plus the carry and the integer it took, the cumulative integer
   flow stays within one half of the cumulative exact flow for every cell at every month (the
   carry is that difference and lies in [-0.5, 0.5)). This is cumulative (systematic) rounding,
   the deterministic counterpart of stochastic rounding; spatial microsimulation's
   integerisation literature finds deterministic schemes that keep totals and remainders
   outperform plain rounding of each cell (Lovelace and Ballas 2013, "Truncate, replicate,
   sample: a method for creating integer weights for spatial microsimulation", Computers,
   Environment and Urban Systems 41, 1-11). Ageing's residue is the same idea at a fifth.
5. **Stochastic rounding is unbiased but adds variance and a random stream.** Rounding up with
   probability equal to the fraction is unbiased in expectation, but adds noise of order the
   square root of the number of cells, needs a seeded stream per cell to stay thread
   independent, and makes two runs that differ only in a far province's draw order diverge.
   The kernel has no random draws today (`specs/pop/SPEC.md`, RNG).
6. **Cost.** A carry per cell is one `f64` per cell: 168 per province, 6.2 MB at the full pack's
   4,594 provinces, written in the snapshot beside the cohort counts. A carry per province and
   sex for births adds two per province. The step is the same loop with one add and one store
   per cell. A fixed-point integer carry would be smaller but quantises the carry, which brings
   back a bias of up to one quantum per month; the kernel computes the exact expectation in
   `f64`, so the carry is kept in `f64`.
7. **Where a cap or the zero floor binds the carry is clamped.** A cell that loses all its
   persons cannot take the deaths its carry asks for; carrying more than one half would kill
   persons not yet there. Resetting the carry to zero when a cell empties breaks the bound for a
   cell that refills (one person at q = 0.375, refilled after each death: three deaths against
   2.25 in six months), so the carry is clamped to [-0.5, 0.5] every month instead, and each
   count is floored at zero (`round` half away from zero can otherwise turn a carry of exactly
   -0.5 into -1). The half-person bound then holds for cumulative totals from the start of a run while neither
   the cap nor the floor binds.

## Recommendation

Carry each cell's remainder: deaths per (province, band, sex, education) cell as
`round(exact + carry)` held to the cell's count and floored at zero, births per (province, sex)
as `max(0, round(exact_s + carry_s))` with `exact_s` the province's births times the sex's share, each
carry the difference clamped to [-0.5, 0.5] in `f64`, zero at the start of a run, in the snapshot. Other integer flows
(education progression yearly, migration and settlement moves) round by largest remainder too;
their bias is measured before they change.
