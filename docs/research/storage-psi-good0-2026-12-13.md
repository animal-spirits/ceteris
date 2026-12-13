# Storage speculation intensity psi for agriculture: the evidence and the block limit

Date: 2026-12-13. Issue #1373 (found by #588). Main 76a2f9c.

## Question

DESIGN 17 P144 sets good 0's speculation intensity psi at 20, derived as psi = lambda s /
(zeta (k + delta)) from a monthly stock-persistence rate lambda = 0.14, cited as "Gorton,
Hayashi and Rouwenhorst (2013, Table 2), 0.14 for grains". With storage on, the full pack's
frictionless calibration fails in one block of 233 (cell 55's, 103 cells): its anchored nominal
scan finds no stable kappa_m. psi 18 and 19 fail, 16 and below pass (#1373, #588). How should
psi for good 0 be set, should one value hold in every block, and how far should it sit from the
limit?

## The persistence evidence

With s = 3, zeta = 1.8, k = 0.009 and delta = 0.003, psi = 138.9 lambda.

Gorton, Hayashi and Rouwenhorst, three versions:

- Published, Review of Finance 17(1), 2013 (Hitotsubashi WP FS-2012-E-002, read in the source):
  I\* is the trailing 12-month mean of inventories, US end-of-month stocks 1969 to 2010, grains
  from USDA terminal and elevator stocks. The text reports only the median across all
  commodities, a first-order autocorrelation "exceeding 0.85" (p. 17), so lambda below 0.15.
  Table 2's rows did not extract; no grain row of the published table was read.
- Yale ICF WP 07-08, 2008, Table 2 (read in the source): I\* an HP trend of log inventories
  (smoothing 160,000), sample to December 2006, monthly rho by commodity:

| Grain | rho | lambda | psi at that lambda |
| --- | --- | --- | --- |
| Wheat | 0.96 | 0.04 | 5.6 |
| Corn | 0.91 | 0.09 | 12.5 |
| Soybeans | 0.76 | 0.24 | 33.3 |
| Soybean oil | 0.97 | 0.03 | 4.2 |
| Soybean meal | 0.71 | 0.29 | 40.3 |
| Oats | 0.94 | 0.06 | 8.3 |

  Six-grain median 0.075 (psi 10.4), mean 0.125 (17.4); wheat, corn and soybeans mean 0.123
  (17.1), median 0.09 (12.5). All 31 commodities: median rho 0.92, lambda 0.08 (psi 11.1).
- NBER WP 13249, 2007 (read in the source): the same method, median above 0.90.

So 0.14 is not a grain figure in the versions read (the published Table 2 grain rows remain
unread, so whether they match the 2008 rows is not checked); it matches the published
cross-commodity bound (1 - 0.86). The grain rows spread over lambda 0.03 to 0.29, wider than the
register's range (psi 14 to 37, lambda 0.10 to 0.27), and GHR summarise with medians.

Other sources give no stock persistence: Deaton and Laroque (1996, JPE 104(5), Table 1) report
annual price autocorrelations (maize 0.756, wheat 0.863, rice 0.829), which the storage model
explains only in part; Cafiero et al. (2011), Gouel and Legrand (2021), Symeonidis et al. (2012)
and farmdoc's stocks-to-use series report none.

## One value per good or per block

No source found estimates storage adjustment speed by country. Abbott (2014, FAO expert
meeting) finds China's and India's public stocks follow domestic targets with little
transmission from world prices, while exporters' stocks are private and price-driven: a
difference between public and private stockholding, not a country parameter of private storage.

## The block limit on the test world

On the p2 fixture with storage on at the approved values except good 0's psi (calibration of
this branch, both modes): psi 20, 30, 40 and 60 calibrate with no finite anchored or nominal
limit; 80 calibrates with the default mode's anchored and nominal limits finite in one block
(57 cells); 120, 160 and 240 fail exactly as the pack does ("the anchored nominal block of cell
0 is unstable at every gain scale down to 2^-12", default mode).

The failing blocks at psi 120 (eta 0.3, three blocks of 57 cells), radius of the anchored map:

| Gains | Radii |
| --- | --- |
| a_o x 2^-12, kappa_m 0, kappa_b at its cap | 1.019, 1.013, 1.023 |
| the same with kappa_b 0 | 0.99989, 0.99970, 0.99943 |
| the stock-flow map at gains x 2^-12 | 0.99984, 0.99969, 0.99975 |
| every kappa_b x 0.1, a_o x 2^-12, kappa_m 0 | 1.008, 1.005, (third not read) |
| good 0's kappa_b alone x 0.1 | 1.036, 1.030, (third not read) |

So on the fixture, at the gains tried, the unstable mode is the good-level anchor term, kappa_b (l_g - lbar),
reaching the stored good's expectation pi^e_og (which follows the cell's whole step under the
anchored rule, trade SPEC, Storage): with kappa_b 0 the map is at its slow storage root, any
kappa_b at its cap pushes it out, and lowering good 0's kappa_b alone to a tenth makes it worse.
None of the caps tried (a_o to 2^-12, kappa_m 0, every kappa_b or good 0's to a tenth) mends it,
consistent with ADR 0613's scan finding no stable scale. The
pack's cell 55 block was not probed here (its pack is on the Mac, busy with #588); that it fails
the same way is an inference from the same error and the same scan.

## Margin

The pack's limit for good 0 lies between 16 and 18 in its worst block. At psi 10.4 the margin is
0.58 to 0.65 of that limit; at 12.5, 0.69 to 0.78. Calibration and P9 refits move the limit; the
per-market storage loop's approved values sat at 16 to 48 percent of their limits (P03d share
0.5). Whether every other block holds at a new value needs a full storage-on recalibration.

## Sources

- Gorton, Hayashi and Rouwenhorst (2013), Review of Finance 17(1); WP versions Yale ICF 07-08
  (2008) and NBER 13249 (2007).
- Deaton and Laroque (1996), JPE 104(5).
- Cafiero, Bobenrieth, Bobenrieth and Wright (2011), J. Econometrics 162(1) (abstract only).
- Gouel and Legrand (2021), NCCC-134 proceedings.
- Symeonidis, Prokopczuk, Brooks and Lazar (2012), MPRA 39903.
- Abbott (2014), FAO expert meeting on stocks.
- The fixture probe: a throwaway build of main 76a2f9c with a scan test over good 0's psi and
  radii printed from `block::nominal_limits`; not committed.
