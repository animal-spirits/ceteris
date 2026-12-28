# RFC 0663. People weigh the rest of world's population rates

Status: accepted
Date: 2026-12-28
Design sections: 5.1, 16; pop SPEC (Pack tables); extends ADR 0897
Release: 1.0, P4 (#1670)
Research: none of its own

## Summary

The CI pack's rest of world has 2.50 births per woman in 2000, and its world 2.18. The United Nations (2020) have 3.2 for the world in 1990 and 2.5 in 2019, so 2000 lies between. The subset builder averages its members' births, schooling and headship by GDP, so Canada counts for more than Nigeria. This RFC averages them by the people they act on.

## Decision

- A. Each rate by those it acts on: births per woman by the women from 15 to 49 at the level of education, the mean age at birth by births, a move into a level of schooling by those at the level below in the band (at the entry split, which all of the band pass, by the whole band), headship by persons of the band and sex. The rest of world then has the births, graduates and households of its members in 2000. It is the rule that its deaths follow already (ADR 0897).
- B. By population. Simpler, but a country with many women without schooling should count more in their row than in that of graduates.
- C. As it is, by GDP. The pack's money rates need that. Births do not.

Recommendation: A.

Decision: A, recommended, taken under Antonio's standing rule (law 9, ADR 0528), 2026-12-28.
Row: ADR 1192

## Results

No stored result moves now: the committed CI pack stays until the owner's machine cuts it again, and its new rows come with that cut. With them the CI pack's world should have between 2.5 and 3.2 births per woman. `families_get_smaller_on_the_ci_pack` prints each country's rate.

## Known limits

- The rest of world has one rate per level for all its members, so it does not follow the shift of its people towards the members with large families.

## Spec changes

- pop SPEC, Pack tables. `subset_ci.toml`.

## Tests

`dropped_countries_aggregate_by_rule`: each of the four weights against its sum by hand, and the weights left out of the pack.

## References

- United Nations (2020). World fertility and family planning 2020: ten key messages.
