# Changelog

## Unreleased

### Schooling goes on rising (RFC 0736, #2224)

- With `section.school_trend` on, off by default, ever more pupils go on into primary and into secondary school, at the pace at which their country's schooling rose before 2000, read from the schooling of its older and younger people. Without it pupils of 2050 go on as often as those of 2000 did, but for income and budgets.

### Pupils no longer leave school too early (RFC 0735, #2226)

- With `section.population` on, some pupils left the ages of schooling before their yearly step came and never made it up. In the Netherlands 80% would have finished secondary school where the country's own rates give 97%. Now every country gets the schooling that its rates are fitted to.

### School budgets and income decide who stays in school (RFC 0734, #2044)

- With `section.population` on, pupils are likelier to take the next step in school when their government spends more per pupil beside what people earn, and a little likelier when people earn more. Both strengths are from published studies (P164). They were zero, so neither did anything.

### More inflation for good leaves output alone (RFC 0733, #2060)

- A nightly test raises every central bank's target by two points for good. Twenty years later no country makes 1% more or less for it. Each country's balance sheets are checked by the tests and no longer planned for every run.

### Slow buyers leave a seller who has nothing left (RFC 0732, #2217)

- With slow trade on (`trade.rho` below 1, off by default), buyers leave a country's sellers at once for the part of their orders that wasn't filled, and come back at the usual slow pace. They went on ordering from an empty shelf for years, so with borders a quarter dearer country after country ran out of oil and stopped.

### Small families go on at their own pace too (RFC 0731, #1920)

- With `section.small_families` on, off by default, a country below 1.77 children goes on with a part of what its births fell in the 1990s beyond the rule. It needs `section.population` and a pack with `econ_fertility_trend`. On the years before 2000 that predicts better.

### New machines leave to recipes what growth does to prices (RFC 0727, #2086)

- With `section.input_choice` and `section.sector_growth` on, both off by default, makers bought less and less beside what they make, since machines answered prices that the recipes follow already. Now they don't, and dear means dear beside the enterprise's own work.

### The credit for unsold goods needs savings (RFC 0724, #1904)

- `section.stock_credit`, off by default, is refused until `section.consumption` is on. Where households borrow without end, borders ten times as dear made prices run away with it.

### What the nightly border check reads (RFC 0728, #1904)

- `x10_restart` reads the whole tenth year, net of the parts that makers use. It read everything made in one month. The limit stays 5%.

### New machines use less of what has become dear (RFC 0727, #2086)

- With `section.input_choice` on, off by default, 6.9% of each enterprise's machines are replaced in a year by ones with the cheapest mix of inputs at the day's prices. By default every enterprise needs what it needed in 2000 for good, however dear it gets.

### People move for what their pay buys, and for the chance of a job (RFC 0726, #2049)

- With `section.expected_wages` on, off by default, migration compares the wage over the province's prices times the chance of a job there. By default it compares wages alone, so a place where jobs go or living gets dearer repels nobody. The flows of the start stay as they are.

### Who may come in, and how easily people move (RFC 0725, #2048)

- A scenario can cap a country's yearly admissions (`admission_cap.<country>`, in persons) and multiply the odds of moving between two countries or inside one (`migration_ease.<origin>.<destination>`). Under a cap those with more compatriots in the country are likelier to be let in (P17 = 0.25, from the record of the United States), and a tenth of those turned away come all the same (P170, no measured share). No country starts with a cap and no stored result changes.

### People pay for unsold goods when these are lost (RFC 0724, #1904)

- With `section.stock_credit` on, off by default, what merchants paid for goods beyond their usual stock stays their debt until the goods sell, spoil or lose value. By default people pay for them in the month in which they go into the stock. With borders three times dearer and the other defaults the CI pack's world makes 0.99 of what it did after 20 years, and 0.71 without the section.

### Faster repricing (#2200)

- The full cost rule works out the cost of the last unit only where it can raise a price. Every result stays the same to the last bit. Repricing takes 1.7 ms instead of 4.1 at 10 goods and 7.5 instead of 18.8 at 45, on one thread of a cloud machine with the CI pack.

### Births fall at each country's own pace (RFC 0722, #1920, #2040)

- On a pack with the new table `econ_fertility_trend`, a country whose births fell faster from 1990 to 2000 than the middle country's goes on faster, and one that fell slower goes on slower; 82% of that is left after each year, as in 197 countries from 1950 to 2000. The same rule for lives did not hold for those years and is not taken. The CI pack has no such table, so no stored result moves.
- The P4 report also compares people in cities and towns with World Urbanization Prospects 2025, and `scripts/p4-gate.sh` runs every line of the P4 gate. `scripts/p5-gate.sh` runs the 32 calm runs that the gate asks for; it ran four.
### Budgets whose revenue and balance belong together (RFC 0721, #2193)

- The builder of the budget tables took a country's spending as revenue less the balance even where the two were of different years or governments, or a donor's. Kuwait and the United Arab Emirates came out with negative spending, which stopped the build, and Sudan with eight times its GDP. Spending now comes from government consumption in those countries, and oil states without tax data take the taxes of another oil state. No pack has the tables yet.

### Factories by province from regional accounts (RFC 0690, #1974, #1975)

- The pack build places manufacturing in 31 countries by their own regional accounts of the origin: Eurostat's NUTS 3 regions, BEA, ONS, Statistics Canada, INEGI, and wages for Belgium before 2003. `config/factory_regions.tsv` says which regions make up which provinces. `va_level_*` gains `accounts` (10) and `dose_output` (11), and level 6 is now the mean of the shares of gridded GDP and population.
- Elsewhere DOSE's industry places it, less oil and gas extraction, and its regions cover the provinces split from them. DOSE's column holds mining, power and construction too, which the pack had taken for manufacturing.

### Changed: a gap in a series fills from the five years before the origin only (RFC 0518, ADR 0812, #226)

- `read::latest`, `latest_year` and `latest_entry` take a series' value from the latest year in [origin - 5, origin], never a later year; `read::nearest` is gone. The WDI tables, the WDI tariff rates, the EIA energy balances and motor fuel use, ICIO's industry accounts, DOSE's manufacturing GVA, the Penn World Table and inequality series and the price levels read this way. `nearest_year` stays for validation data only (WID). Headship census years (ADR 0721) and ICIO's income years are unchanged (#1530).
- The pack format goes from 3 to 4 (RFC 0519, ADR 0814), so a build from before the origin year refuses the new packs. The full 2000 pack and the CI pack were built again on 31 December, and every digest of their tables moves with the format. GDP, people, tariffs and output by province change where a 2000 value had come from a later year; 71 countries lose a measured value to an estimate, none is left without one.
- The trade fit was made again on that pack: `GOOD2_THETA_FITTED` goes from 8.9075 to 8.6041 and epsilon from 0.39019 to 0.38991 (`fits/epsilon-3e0b732.json`; the fit of 19 December, which nothing reads any more, is gone). Only runs on a pack take it, so the fixture's hashes stay (#1555, #1552).
- The fit of that elasticity rebuilt only the border crossings at each value it tried, so its answer depended on the value it began from. It now rebuilds every leg, and leaves the gateway masses alone (RFC 0688).
- The shadow economy's reader joins country names broken over lines and checks each table against the count in its title; military spending is read by its column's name. A build whose budgets do not add up names every country that fails. The pack has no tables of the public finances yet.

### Sectors that grow at their own speed (RFC 0693, #221)

- `section.sector_growth` (off by default) has what a worker makes grow fastest on farms and slowest in services, as in 29 countries from 1956 to 2000, while the world as a whole grows as before. Food and goods get cheaper beside services, and work moves to services.

### One catch-up rate for every sector (RFC 0692, #536)

- Two kernels that no run used are deleted: a faster catch-up for factories, which the national accounts of 64 countries do not show, and a rule for workers who move between informal and formal work, which had no data. Five free parameters go with them.

### Poorer countries catch up (RFC 0691, #220)

- `section.catch_up` (off by default) has a country gain on the United States in productivity by how far it is behind and by how well its people are schooled. The rule is the one of ten that best predicted 1960 to 2000. It takes the place of the drift of the years before 2000, which predicts worse than no change at all.
- The pack build writes `econ_catch_up`: each country's productivity and human capital against the United States' in 2000, from the Penn World Table.

### Who moved between countries, and who lives in cities (RFC 0689, #1977, #949)

- The pack build works out how many people moved from each country to each other one from 1995 to 2000, from the UN's migrant stocks and population prospects. The published estimates it would have used state no licence. `econ_migrants` is written where the UN's workbook is cached.
- The grids of cities, towns and countryside come from the Joint Research Centre's bucket on AWS as plain GeoTIFFs, since its own server no longer sends them.
- `cargo test -p ceteris-pack --test optional_tables -- --ignored` reads the real files of these tables, of the public finances and of the fuel taxes.
- The text of the shadow-economy paper is read as Windows-1252. The reader took it for UTF-8 and stopped on the real file. `scripts/finance-tables.sh` adds the tables of the public finances and the fuel taxes to a finished pack and proves that its other tables stay the same.

### The P5 gate runs from one script (#1188)

- `scripts/p5-gate.sh` runs every line of the P5a gate and times P5b on one commit, with the gate's settings and with the defaults, and prints which lines are within their limits.

### A month with banks uses every core (#1942)

- `ceteris run` keeps the threads of its pool awake until the run ends (`ceteris_core::awake`), so they are at full load for that time. Banks' losses and loans, mortgages, transfers, prices and the clearing of markets run on every core. On the CI pack with banks and 4 threads a month takes 35.0 ms, 38.1 before. No result moves.

### Runs with sections on have stored hashes (#1455)

- `tests/golden/p2-sections.txt` holds the state hashes of the fixture over 20 years with money, banks, people and the remaining sections switched on. Until now only the default run was held to its hashes, so a section could change what it does unseen. No existing hash moves. `p2-as-built-rule.txt`, which nothing read any more, is gone.

### The last stage of the distance fit finishes (RFC 0688, #1529)

- `calibrate` with the distance fit on gives each class of goods its own scale after the search for epsilon. On the full pack of 2000 that stage ran out of time: it looked for scales at the far end of what is allowed, where trade hardly balances, and threw them away. It now searches outwards from the scale a class has, solves world trade once per look, and prints each look. With `--fit-cache` a fit that was stopped goes on where it was. The fit moves within its own tolerance.
- A class whose trade falls with distance more than the data's on freight alone takes s_c 0. The search could stop just above 0 on halved steps and end the fit in an error; it now goes to 0 (#1974).

### Credit while prices run away (RFC 0684, #1904)

- With `section.banks` on, inflation above 15% a year no longer makes loans cheaper for firms and households. Until now a hyperinflation had households want e to the 18 times their mortgages for each 100% that prices rose faster than the interest rate, and borrow all that savers had, which fed it. Banks lend less, not more, where inflation passes 15%.
- With `section.capital` on, building work that a firm plans but can't do for want of goods no longer counts as money spent, nor as national income.

### A currency drops zeros (RFC 0686, #1904)

- With `section.fx` on, a currency drops three zeros at the start of the month after its prices pass a hundred times the opening's, as Brazil's did five times. Nothing real changes, and money keeps fitting the ledger in a hyperinflation, where it stopped the run. The event log says when it happens (system 246), and a calm run of the gate's tests in which it does counts as one that stopped.

### When a currency falls freely (RFC 0683, #1949, #1962)

- With `section.currencies` and central banks on, a currency falls freely while its prices are more than 40% above those of a year ago. Its people then learn inflation at 17% of the gap a month, as Hungary's did from 1921 to 1925, where it is 1.3% elsewhere. And its expected exchange rate falls as fast as its prices rise. It used to close 1.9% of its gap to purchasing power a month whatever prices did, so in a very high inflation the currency hardly fell. Both sections are off by default.

### The whole world grows (RFC 0681, #220)

- `section.growth` (off by default) has what a worker can make rise by 1.85% a year in every country, the pace of 113 countries over the last 118 years. Until now no country got richer in the long run. Capital, wages and money grow with it, so prices stay where they are.
- `cargo test -p ceteris-pack --test catch_up_backtest` holds rules for how fast poorer countries catch up to the record of 1960 to 2019. Its study is `docs/research/catch-up-backtest-2026-12-29.md`; the rule itself comes later.

### Measured price limits can be kept between runs (#1884)

- With `CETERIS_LIMITS=folder` in the environment, the gains at which a run's prices, wages and stocks are stable are written to that folder and read back bit for bit by the next run with the same map, parameters and measuring code. Each member of an ensemble measures its own, minutes of processor time on the CI pack, and used to do so again in every process.

### A seller short of goods asks its whole cost (RFC 0682, #1961)

- A market with more orders than goods moves its price toward what the goods cost to make. A month's move was held to a factor of e^0.3, so where makers needed each other's goods and one price had run ahead, all of them rose by that factor and those that sold below cost never opened again. One calm run in 32 on the full map stopped that way after 19 years, with prices in Burundi millions of times higher. The limit no longer bounds the way to the cost; it still bounds what orders and stocks do to a price.

### Goods ship for both kinds of buyers at once (#1942)

- A month works out where each good ships for firms and for households in one pass over the routes, side by side, instead of one pass each. That step takes a third less time on the CI pack, and a month with banks 5% less on one thread and on four. No result moves.
- Delivered prices, worked out in the background while goods arrive, share each good's routes out over the cores. They took one good on one core each, so 7 cores at most worked on them.
- The payments along the routes are written where they belong at once, not first in each task and then copied one after the other.

### One core does less of a month alone (#1942)

- The yearly snapshot writes investment that is still being built on every core, and the bytes are the same. What capital adds to each maker's output and what each government buys in its provinces are worked out on every core, and handing each core its part of the ledger takes less sorting. On the CI pack with banks, what one core does alone falls by 16%, from 38.8 to 32.4 million instructions a month. No result moves.

### Makers' hiring plans are worked out once a month (#1942)

- To keep wages from swinging, a month asks how fast hiring falls when the wage rises. It worked out every maker's hiring and every province's local supplies twice more for that, at a slightly higher and a slightly lower wage. A formula now shows when the answer cannot matter, which is every month in every province of the CI pack, and the two extra rounds run only when it could. The labour step takes half the time, and a month with banks 11% less on one thread and 8% less on four. No result moves.

### A month takes less time, and is timed as the program runs it (#1939, #1942)

- Taxes, transfers, dividends, loans and mortgages are paid country by country on several cores, schooling runs on every core, and banks look only at their own country's firms when they call in loans. The yearly snapshot is written on every core, the checks at a month's end run side by side, and hiring asks for each province's shortages once less. No result moves. On the CI pack with 4 threads a month takes 9% less time with money and 5% less with banks.
- The months of `ceteris run` run among the worker threads. They used to run beside them, so each of a month's hundreds of parallel steps woke the workers and put the month itself to sleep. The yearly snapshot is compressed while the next month runs.
- `flatness` uses the memory allocator of the `ceteris` program, as section 19 asks (ADR 0297). It used the system's, which made a month 6% longer than in the program. Earlier figures of the full pack were taken that way.
- `ceteris run` ends with a line that says how many months it ran and that money and goods add up in each, and with the population on how many people there are at the start and at the end.

### Earnings abroad come after the wear of capital (RFC 0685, #1860)

- The pack gave the owners of foreign firms their share of the whole operating surplus. The part of it that only replaces worn capital now stays with the host, as the balance of payments counts it. So income from abroad is smaller, and with it what each country's trade has to balance. It comes with the next build of each pack, so no result moves yet.

### Ships do not sail over Honshu, Java and three other necks of land (#1958)

- Ships from Nagoya and Osaka reached the Sea of Japan over land, 560 km from Nagoya to Niigata where the sea way through the Kanmon Strait has 1,810. So did ships between the two coasts of Java, Sulawesi, New Zealand's North Island and Nova Scotia. Five more lines in `chokepoints.toml` stop them, as RFC 0678 did at Panama. It comes with the next build of each pack, so no result moves yet.

### Ships do not sail over land (RFC 0678, #222)

- The sea lanes of the pack crossed Panama and the Kra isthmus of Thailand, where land is narrower than the sea grid's cells, so ships between Europe and East Asia took a way 800 km too short, no ship paid the Panama Canal, and closing Panama, Malacca, Singapore or Dover changed nothing. Two lines along the land now stop them, and a line across each strait closes it. It comes with the next build of each pack, so no result moves yet.

### Greenhouse gas emissions by country (RFC 0680, #221)

- `ceteris run --history` also writes `run_history_emissions`: what each country emits of CO2, methane and nitrous oxide a month, by source, from the fuel its firms and households burn and from what its mines, factories and farms make. It starts from the new pack table `econ_emissions`, what each country emitted at the origin by PRIMAP-hist. No pack has the table yet, so nothing is written until the next build. No result moves.

### Canals and straits close by chance (RFC 0679, #222)

- `section.chokepoints` (off by default) closes each of the ten canals and straits of the map as often and for as long as those that closed since 1900: once in 25 years somewhere, for four years on average. Goods go round a closed canal, and pay 114 dollars a tonne more to pass a strait or take another way. No result moves.

### The state's part of oil, gas and power can be switched on (RFC 0677, #629)

- `section.state_cells` (off by default) pays the state its part of the profits of oil, gas and power, from the new pack table `econ_state_share`, and the government spends the same share of them as of its taxes. No pack has the table yet, so the switch is refused by name. No result moves. Three kernels are left that no run can reach, as many as ADR 0353 allows.

### Payouts, lending and the markets of local goods run on every core (#1942)

- What enterprises pay their owners, their interest and their loans, what households plan to spend, and the markets of local goods are worked out for blocks of provinces at once. What each enterprise makes, which monetary policy, budgets, investment and housing all read, is worked out once a month and not by each. No result moves. On the CI pack with 4 threads a month with banks and budgets on takes about 51 ms, 55 before.

### One good's shipments run on several cores (#1939, #1941)

- The dispatch of a good and the payments of its crossings are shared out within the good, where each good was one task, and firms' investment works out its independent parts at the same time. No result moves. It helps machines with more cores than traded goods: two goods on 4 threads take a quarter less.
- `flatness` sizes its made-up budgets after every other section is on, on the bases that `section.fiscal` itself reads, so that the section opens for every country. The made-up budgets of the last two runs on the full pack were refused.

### A full pack build records the sources typed into the config (#1952)

- The build of the full pack stopped after its last table because the pack did not record Wurgler's estimates, which are typed into `investment_elasticities.toml` and come from no fetched file. The sources of this kind (currencies, these estimates and moves between provinces) are now one list that the tables' lineage and the pack's record both read. No table changes.

### Births, deaths and ageing run on every core (#1944)

- With `section.population` on (off by default) the month's deaths, exits and births are worked out for many countries at once. No result moves. On the CI pack with 4 threads they take 9.5 ms a month, 38 before.

### Banks and budgets run on every core (#1942, #1941)

- The sections of the banks milestone are spread over the cores, and the record of ship traffic is written while the trade payments are posted. No result moves. On the CI pack with 4 threads a month with banks and budgets on takes 70 ms, 95 before #1939 and this change.
- `flatness` can time public budgets on the full pack: its made-up budget holds each tax to what a rate of a half collects on the country's own base.

### BEHAVIOUR: a nation holds the record of long lives (RFC 0676, #1920)

- With `section.population` on (off by default) the country that the others' life expectancy follows has at least 100,000 people. On the full pack it was Monaco and is now Japan, so lives are about 0.35 years shorter ten years on. The CI pack keeps its leader.

### The money sections run on every core (#1939)

- Full cost, investment, monetary policy's view of output, the work that profits pay for, the netted payments of trade and the check of public budgets are spread over the cores. No result moves. With the money sections on a month on the CI pack takes 65 ms instead of 79 with 4 threads.

### BEHAVIOUR: very small families grow again, and poor countries' lives no longer too fast (RFC 0674, #1920)

- With `section.population` on (off by default), births per woman below 1.77 go back towards it, 11% of the way in five years. They stayed where they were.
- A country's income counts again for how fast its lives grow longer. On the full pack every country counted as equally rich, since a territory with output and nobody in it made the rich countries' mean income no number.
- The report of the P4 gate prints the figures of 2000 and each country's income as well.

### The distance fit starts near its answer (RFC 0675, #1478)

- `calibrate` with the distance fit on searches the border frictions and the elasticity of coal and other mining outwards from the values fitted before. From the far ends of their bands one try could take hours on the full pack. The fit moves within its own tolerance. The CI pack, which has no distance fit, does not change.

### Gradient runs follow the full cost of a short market (RFC 0672, #1931)

- The smoothed calibration build takes soft forms of the four kinks of `section.full_cost`, and derivatives with respect to `econ.sigma_fl` pass through it. An ordinary run keeps its results to the last bit.

### BEHAVIOUR: price cuts on unsold stock are on by default (RFC 0673, #1907, #1932)

- Every world opens with `section.markdowns` on: sellers with more than twice the stock they aim for cut its price until it clears, and its makers stop until then. The value 0 at the start of a run switches it off. All state hashes change.

### BEHAVIOUR: people change the inflation they expect twice as fast (RFC 0671, #852)

- The inflation that prices and wages follow moves by 1.3% of each month's surprise, which others have fitted to surveys with the same rule. It was 0.6%. All state hashes change. In 50 calm years output and jobs move by 0.01% at most and price levels by 0.07%. Calibrated packs stay valid.

### Makers stop at a full warehouse (RFC 0670, #1932)

- With `section.markdowns` on (off by default), makers of a good that keeps a stock stop at twice its target, where sellers start to cut the price, and their price falls while they stand idle. Before, a small industry could grow a hundredfold for orders that were not there and stop and start again every few years, and Slovenia never came to rest after borders grew a tenth dearer.
- With `section.output_target` on (off by default), the price of a maker that has stopped reads what it could make, as that of the others does.

### BEHAVIOUR: gradual refill, contract shares and full cost are on by default (RFC 0666, #1907)

- Every world opens with `section.local_refill`, `section.contract_shares` and `section.full_cost` on. With the money anchor (`trade.anchor`) `section.full_cost` stays off. The value 0 at the start of a run switches one off. All state hashes change; a calm run moves by 0.03% at most.

### How often firms close is checked against a record (RFC 0668, #535)

- With `section.entry_exit` on (off by default), 9.6% of firms close in a calm year. Canada's record of 2000 to 2008 has 9.0% closing and 10.8% starting. Nothing changes in a run.

### New diseases break out by chance (RFC 0669, #222)

- With `section.epidemics` on (off by default, needs `section.population`), a new disease breaks out about once in eight years, almost always a small one. One as deadly as that of 2020 comes about once a century, as in the record since 1600. It spreads from country to country, kills by age as one of the five pandemics from 1918 on did, and people who keep apart while many die lose hours of work. The event log says where each began and how deadly it is.

### BEHAVIOUR: investment and full cost follow the size of a country (RFC 0665, #1924)

- With `section.investment_rule` on (off by default), what a change of the capital that firms want adds to orders is a share of the month's orders, where it was one of the orders of the first month. In a country whose output had halved investment swung twice as hard.
- With `section.full_cost` on (off by default), the normal employment that bounds a seller's cost moves with the workforce.

### Scarce local goods are shared by contract (RFC 0667, #1904)

- With `section.contract_shares` on (off by default), enterprises of a province share power, building or services that are short by what each used at the opening. Shared by what each wants, a shortage of two of them could fall to nothing and stop the province for good. With `section.full_cost` on, what enterprises go without moves the good's price toward its cost, so that it pays to make it again.

### BEHAVIOUR: spare stock is goods (RFC 0664, #1907)

- With `section.full_cost` on (off by default), the price of a seller that cannot fill all its orders from what it made and its stock above target moves toward its full cost by the share that it cannot fill. Before, it jumped to full cost at the first order too many, even with years of unsold stock: with `section.markdowns` on as well prices settled up to 6% off, and a world at rest never came quite to rest.

### DATA: people weigh the rest of world's population rates (RFC 0663, #1670)

- `pack subset` averages the births, schooling and headship of the countries it merges by the people that each rate acts on, where it took their GDP. The committed CI pack changes at its next cut.

### BEHAVIOUR: families get smaller (RFC 0662, #1920)

- With `section.population` on, women of the same schooling have fewer children each year, by 0.049 births per woman, until their country has 1.77. Before, they had as many as in 2000 for ever, and only more schooling lowered births.

### BEHAVIOUR: a bank loses no more mortgages than it holds (#1919)

- With `section.banks` on, an archetype could be charged for more losses on mortgages, or on loans to enterprises, than it held of them. Its balance went below zero and the run stopped. The others now bear what is over. Runs where every archetype holds enough stay the same.

### BEHAVIOUR: what not working is worth moves with what work pays (RFC 0661, #1904)

- `section.outside_option`, off by default. The floor of the wage, 47% of the base wage, falls and rises with the country's own real wage. With borders twice as costly every country then has at least 79% of its people of 2000 at work after twelve years, where Estonia had 21% and Malta 8%, and the run no longer stops before its 32nd year.

### BEHAVIOUR: governments limit mortgages by themselves (RFC 0660, #219)

- `section.lending_limits`, off by default, over `section.banks` and `section.housing`. A country tightens its limit on what may be lent on a home in about 7.5% of years, by 7.1 points, and loosens it as often once it has one, by 7.9. It tightens more often as credit grows faster than output. Before, only a scenario moved limits. Snapshots without the section are unchanged.

### BEHAVIOUR: the IMF lends to governments that lenders shut out (RFC 0659, #217)

- With `section.fiscal`, `section.monetary` and `section.currencies` on, a government that defaults gets 4% of its GDP over three years and pays it back over the next two. Before, it had to live on its revenue from the first month. Snapshots without such a loan are unchanged.

### BEHAVIOUR: stocks refill more slowly under an output target (RFC 0658, #1904)

- With `section.output_target` on (off by default), enterprises plan to close 12.5% of a gap of stock in a quarter, where they closed 35%. Before, the refills started a stock cycle that grew over decades in 9 of 32 members.

### BEHAVIOUR: banks lose when their government defaults (RFC 0656, #575)

- With `section.fiscal` and `section.banks` on, a government's default takes 41% of its banks' capital in an emerging country and 22% in a rich one, for the bonds of it that they hold. Before, households bore the whole loss and lending did not change. A bank that has lost capital for any reason also renews fewer loans, 1.5% of them a year for each point that it lacks.

### BEHAVIOUR: lives grow longer (RFC 0657, #1783)

- With `section.population` on, life expectancy rises: with medicine in every country, faster where people die younger than income explains, and with income. Before, people lived as long as in 2000 in every run. Population sections of older snapshots are refused.

### BEHAVIOUR: governments close large deficits (RFC 0655, #1910)

- With `section.fiscal` on, a government whose deficit over the last year, interest included, is above 4.75% of GDP cuts its spending by 1.5% of GDP a year until it is not. Before, a government that spent 5% of GDP more than it took for ever ended in runaway inflation. Fiscal sections of older snapshots are refused.

### BEHAVIOUR: governments pay for their debt and can default (RFC 0654, #217)

- With `section.fiscal` and `section.monetary` on, new public debt pays more where a country owes more than in 2000: 0.45 points per 10% of GDP in emerging countries, 0.26 in rich ones that share their bank and 0.03 in rich ones with their own. The first two also pay what lenders ask of everyone (`section.risk_appetite`).
- Governments can default, by a chance that follows from their spread: about 2% of average emerging countries a year. Lenders lose 37% of the debt and stay away for 5.1 years on average, in which the government spends no more than it takes. Each default is in the event log. Rich countries with their own bank never default.
- Fiscal sections of older snapshots are refused.

### BEHAVIOUR: households can buy less while money is dear (RFC 0653, #1906)

- `section.dear_money`, off by default and on in the rate-shock gate with banks. The consumption rule never read the interest rate, so households bought less after a rate rise mostly because their enterprises lost money on goods that did not sell. They now buy less by the published elasticity while their central bank's rate is above its neutral one, and a quarter of them hear of it in a quarter.

### BEHAVIOUR: with an output target, services are made to order in frictionless runs too (RFC 0652, #985)

- With `section.output_target` on (off by default, on in the border test of the P5a gate) and wages that clear the labour market, an enterprise of a local good hires for no more than it expects to sell. It used to employ whoever the wage left over, and paid them on an overdraft that nobody could repay, which made money without end. Runs with sticky wages do not change.

### Added: the pack holds how strongly each country's investment follows the growth of an industry (#1329)

- `econ_countries` gains `investment_elasticity`, Wurgler's (2000) estimate for his 65 countries and their mean for the others. `section.investment_rule` scales its reallocation between industries by it (ADR 0695). That part of the rule stays at zero until it is fitted on the full pack (#1328), so no run changes.

### Added: the pack build reads each central bank's own reserves (RFC 0651, #1894)

- `econ_monetary` gains `reserves`, total reserves of the December before the start over that year's output, and `reserves_source`. A run with `section.monetary` and `section.fx` on starts each bank with those, and with the 9.4% of RFC 0647 where the pack has none. Neither committed pack has the columns, so no run changes until they are cut again.

### BEHAVIOUR: with capital on, investment stays in its province (RFC 0650, #1899)

- `section.capital` (off by default) split each country's investment over its enterprises by profit, wherever they are, and took it from the owners alone. Now each province keeps the investment that its households made, and every household gives up the same share of its income for it, as before the section is switched on. A run without a shock no longer loses jobs over it: Malta lost 21% in five years.
- Snapshots of runs with the section on hold one more number per enterprise. Older ones do not load.

### BEHAVIOUR: with an output target, services are paid for when they are sold (RFC 0649, #985)

- With `section.output_target` on (off by default, on in the border test of the P5a gate), an enterprise of a local good earns what its market sold. It was paid for all it made, and the country's owners paid for what nobody bought. After borders ten times dearer that left households with a debt that took decades to pay off.

### Added: a run without a shock may not swing more than the record (RFC 0648, #1896)

- In each decade the standard deviation of inflation over a year must stay at or below that of 1999 to 2018, in the 11 economies that have it. The pack CI checks one run of 20 years. `swings_report` prints which draws break it, over `YEARS=100` for the draws of a fit.

### BEHAVIOUR: central banks start with foreign reserves (RFC 0647, #1894)

- With `section.monetary` and `section.fx` both on (off by default, on in the rate-shock gate), every central bank but the one of the largest currency starts with reserves of 9.4% of a year's output. They had none, so a currency tied to the dollar or the euro let go in the first month in which it was sold on balance, China's in month 1.

### BEHAVIOUR: companies order fewer machines and buildings when these get dear (RFC 0646, #1887)

- With `section.investment_rule` on (off by default, on in the rate-shock gate), orders now answer the price of capital goods over that of what a country makes. In the end companies want about 1.5% less capital for each 1%, equipment at a faster pace than structures. Orders ignored that price before.

### BEHAVIOUR: with slow trade on, buyers leave a dear seller as they leave a taxed one (RFC 0645, #1188)

- With S12 on (off by default, on in the rate-shock gate), the orders of an origin fell by at most 2.2% a month whatever its price. A small country that the world wants more from could then raise its prices without end. Orders now answer a price as they answer a tariff of the same size.

### BEHAVIOUR: without banks, enterprises do not invest what they cannot pay for (RFC 0644, #1188)

- With `section.investment_rule` on and `section.banks` off, an enterprise could order capital goods without end on an overdraft that costs nothing. A country that wanted more than it could make bid up its prices thousands of times. An enterprise now cuts its orders by the part of the last quarter's investment that it could not pay for, as it does with banks.
- `border_report` says whether prices are at rest by ADR 1131 and which countries' prices move (#985).

### BEHAVIOUR: enterprises can change what they pay out slowly and repay their banks with the rest, and loans to buy homes are not income (RFCs 0642 and 0643, #1838, #736)

- `section.payouts`, off by default and on in the rate-shock gate with banks. An enterprise that invested less paid what it saved to its owners in the same month, and households spent it, so a rise of the policy rate raised household purchases in its second year. What it pays now follows what it earns, 30% of the gap in a year, and the rest repays its loan.
- Households spent every new mortgage as income. Of what the mortgage rate moves of them they now spend the 35% that is taken out in cash, and the rest passes to the seller of the home (RFC 0643, #736).

### BEHAVIOUR: a seller short of goods asks what its orders cost to make (RFC 0641, #1881)

- With `section.full_cost` on (off by default), one order more than goods lifted a price at once to the cost of a fully staffed enterprise. In the small test world a payment of 1% more money raised prices by 4.5% in three months. The price now rises with the orders up to that cost, and prices rise by at most 1.1%.

### Fixed: transfers between countries scale with income before tax (RFC 0639, #1860)

- With the fiscal system on (off by default), royalties, duties and the tax on profits left the income that the transfers scale with, so they were too small, by 5% in the small test world. National income now counts what the government receives.

### BEHAVIOUR: mortgages stay low for years after a rise of the rate (RFC 0638, #1871)

- With `section.banks` and `section.housing` on (off by default), what households owe goes 12% of the way in a year to where the mortgage rate brings it, as in 14 rich countries since 1870. It came back at 35% a year when the rate fell. With `section.output_target` on too, the rate-shock score now meets every criterion.

### Fixed: clearing prices survive a month without an answer (#1869)

- With `econ.price_formation` = 1 (off by default), a province that starts to hire where nobody works stopped the run, and one market that could not clear kept every price in the world at last month's. Both are fixed: with doubled border costs prices clear again from the third month.

### BEHAVIOUR: the stored run of the small test pack is taken again (#1604)

- `tests/golden/pack-ci-state.txt` holds the hashes that the pack fitted on today's trade elasticity (#1646) gives, equal on two kinds of processor since #1856. The stored ones were from before that elasticity. Wages and output move by about 0.001%, single cells by up to 3.1%. Approved by the owner on 2026-12-26.

### BEHAVIOUR: a currency out of line with prices is expected to come back (RFC 0636, #1864)

- With `section.fx` and `section.monetary` on, the expected exchange rate goes back to purchasing power, half the way in three years as in the data. It followed the rate's own past, so with slow trade a currency could rise without end, and every run of 100 years stopped. The sections are off by default.

### BEHAVIOUR: households that save open with the deposits they had (RFC 0634, #217, #1295)

- With `section.consumption` on, households open with 10.5 months of income, the middle of six countries in 2000, and aim to go on holding it. They opened with next to nothing, so every such run began with a boom, and with slow trade prices never settled. The section is off by default.

### Fixed: slow trade is as slow for an exchange rate as for a price (RFC 0630, #1295)

- With sourcing inertia on (`trade.rho` below 1), buyers answered a change of price over months and the same change of an exchange rate at once. They now answer both alike. Off by default.

### BEHAVIOUR: central banks move slowly and investment answers its cost a year later (RFCs 0632 and 0633, #217)

- With `section.monetary` on, a floating bank's rate goes a fifth of the way to what its rule asks for in a quarter, as in the studies that the rules come from. It went the whole way every month, so banks reversed a rise within half a year.
- With `section.investment_rule` on, a dearer cost of capital lowers investment from the second year. The study behind the rule finds nothing in the first, and the model had it start at once. Both sections are off by default.

### BEHAVIOUR: dearer mortgages are fewer, and the rate-shock score counts them (RFC 0631, #217)

- With banks and housing on, 7% less is lent anew per point of the real mortgage rate on homes of the same price, as rises of the short rate did in 14 rich countries over 140 years. The P5b rate-shock score switches `section.housing` on and counts mortgages in private credit, which are four times what enterprises owe in the United States. With the changes of RFCs 0632, 0633 and 0635 the score meets every criterion at both gates: a rise of a point takes output down by 0.16% after six months, and prices and real credit by 0.10% in the years after. Both sections are off by default.

### BEHAVIOUR: a run with investment starts steady (RFC 0629, #1848)

- With capital on, enterprises open with the materials their investment needs, a country's transfers count what its enterprises keep for investment, and owners abroad receive their share of profits before investment. Every such run opened with a boom and a bust, and the United States lost 1% of its output a month abroad. In calm runs on the small test pack inflation in the United States now moves by 0.19 points, not 0.53, and in Germany by 0.25, not 0.72. After a rate rise prices meet their target with banks on, and what companies owe does not (#217). Capital is off by default.

### BEHAVIOUR: enterprises borrow less when the central bank's rate is higher (RFC 0628, #217)

- With banks on, the debt an enterprise aims for falls by 2.8% per point of the real policy rate, as loans did in the euro area. It answered only what banks added to their rates, so lending hardly fell after a rise. Banks are off by default.

### Added: how far the model moves beside the record (#1848)

- `swings_report`: the standard deviations of inflation, growth and the policy rate over 20-year runs without a shock, beside those of the record. On the small test pack the middle of 32 runs moves less than the record in every country it reads.

### Fixed: `blame` keeps the edits of the baseline, and freely set wages read no forecasts (#1855)

- `ceteris blame` ran a branch with only its own edits, so on a branch of a branch each edit was ranked in a world without what the baseline did. It now runs the whole branch and leaves out one of its own edits at a time.
- With `section.output_target` on, a run with frictionless wages computed forecasts of orders that T4 then read, so its prices moved. It no longer does.
- `econ.drift_half_life` (P153) can be set by name in a scenario's `params`, like the other registered parameters.
- The core, trade, economy and workbench specs describe what is built: the distance cost of trade and its fit, export taxes, five trade-elasticity classes, dividends by wealth, the order of the systems and what is checked every month.

### Fixed: a calibration computes the same bits on every machine (RFC 0627, #1604)

- The calibration, the reference model and the inference crate take `exp`, `ln`, `pow` and the rest from the pure-Rust `libm`, as the engine does. The platform's differ in the last bit between processors and systems, so the stored state of the small test pack, which the nightly calibrates again, could only match on the machine that stored it.
- A calibrated pack moves in its last digits when it is next cut. The reference model's solves take up to 1.9 times as long.

### Added: prices that clear every market, as a second way to set prices (RFC 0465, S01, #207)

- `econ.price_formation` at tick 0: 0 for the stock-flow rule, the default, 1 for clearing prices. Before a month's hiring a search finds the prices and outputs at which every enterprise's marginal cost is its price and its orders are its output, to 0.1%.
- The state a calibration starts from, where the rule rests, clears at its own prices. `clearing_report` compares the two over twenty years.

### Added: a seller short of goods asks at least what they cost (RFC 0626, #1848)

- `section.full_cost`: a market with more orders than goods asks at least the full cost of a unit, its inputs, wages and normal return on capital. The price rule reads no cost, so in one ensemble member electricity in Malta sold below cost for ten years, its makers closed, nothing that needs electricity could be made, and prices ran away until the ledger overflowed.
- `policy_shock_ci`, `crisis_report`, `member_report`, `pass_through` and `spending_multiplier` run with it on. It stays off by default until the goldens are next approved.
- `member_report` has `the_country_whose_prices_run_away`: the country whose prices rise most in a member's run, month by month, with and without the section.

### Fixed: the nightly run can reach its last checks (#1604, #1834)

- The small test pack has `econ_monetary`, the central banks of its currencies, cut from the full pack for the branch of #1708. The accounting check with money on, which stopped every nightly for want of it, passes: every state's matrices close every month for two years. `monetary_switches_on` runs again.
- The short-run fit runs in the nightly's `gate` job, not in `reference`, which it carried past two hours.

### Added: export prices that stay put in dollars or euros (RFC 0625, #1847)

- `section.export_prices`, off by default: countries price their exports in dollars or in euros and change 9% of the prices a month, as in United States data. Import prices then follow a currency over a year and not at once, and the exporter keeps or bears the difference.

### BEHAVIOUR: currencies answer policy rates as strongly as in the data (RFC 0624, #1843)

- With `section.fx` and `section.monetary` on, a surprise rise of a policy rate by a point strengthens the currency by 2.45% at once; it was 0.08%. The currency follows how tight the bank is, the rate less inflation less the neutral rate, so a rate that only makes up for inflation moves nothing.

### Added: households that save part of what governments borrow (RFC 0623, #1657)

- With `section.fiscal` and `section.consumption` on, households save 19% of a lasting deficit within a year and 41% in the end, as in the euro area, and keep that money out of their spending. Deficits raise prices less, and government spending keeps nearly all of its effect on output.
- Snapshots of runs with the consumption rule on from earlier builds are refused.

### Added: the public debt of 2000 (RFC 0622, #1657)

- With `section.fiscal` on, each country starts with the debt it had at the end of 1999 and pays interest on it. Its account and the account of those who hold the debt open with the section, so runs without it do not change.
- A government pays its interest rate less last year's inflation and trend growth, which shrink a debt in the data and are left out of a run at rest. A steady debt now stays steady. Packs get a new column, `inflation`, in `econ_monetary`; older packs still load and use the inflation target.
- Snapshots of runs with the fiscal system on from earlier builds are refused.

### Added: enterprises that produce what they expect to sell (RFC 0621, #1839)

- `section.output_target` keeps an enterprise from hiring for more than the orders it expects and the stock it wants. Falls in demand now cost output and jobs, not prices alone, and idle capacity lowers prices. Off by default.

### Changed: investment answers its cost within years (RFC 0619, #1837)

- With `section.investment_rule` on, enterprises order the change in the capital they want over about two years, as the study behind the rule measures it, where they left it to follow as capital wears out. A dearer loan or a fall in sales now cuts investment more at first and as much as before in the end. Loan rates follow the policy rate in part, as long yields do. Snapshots of runs with the rule on from earlier builds are refused.

### Added: a price of risk shared by the whole world (RFC 0620, #217)

- `section.risk_appetite` adds a premium that lenders everywhere ask, high in bad years for risk and low in good ones, to the cost of capital, mortgage rates and company debt. Its swings are those of United States bond markets since 1973, and it rises with surprise rate rises and bank losses in the largest economy. Off by default; it needs `section.investment_rule`.

### Changed: the rate-shock gate refills stocks of local services over months (RFC 0618, #1188)

- `policy_shock_ci`, `crisis_report`, `member_report` and `spending_multiplier` run with `section.local_refill` on. Refilled at once, building and services in Malta swing up and down until the ledger overflows in one of four 20-year runs. The switch stays off by default until the goldens are next approved.

### Added: budgets that answer debt and the output gap (RFC 0617, #1829)

- With `section.fiscal` on, a government spends more when its country's output falls below potential and less as its debt grows, by estimates on 56 countries. It spent a fixed share of the month's revenue before. Snapshots of runs with governments on from earlier builds are refused.

### Added: cycles of credit and house prices against the data (RFC 0616, #217)

- `crisis_report` also prints how often, how long and how far real credit and house prices fall, beside the record of 21 rich countries. The model falls about as often and much less far.

### Added: companies borrow and invest less when banks withhold credit (RFC 0615, #575)

- With `section.banks` and `section.capital` on, enterprises aim for less debt where banks short of capital charge more, and give up a third of the credit they lose in investment. Snapshots of runs with banks on from earlier builds are refused.

### Added: a count of crises against the data (RFC 0614, #217)

- `crisis_report` counts how often banking, currency and housing crises start in runs of any calibrated pack, beside the database of Laeven and Valencia. The model has fewer than the data so far.

### Added: limits on what may be lent on a home (RFC 0613, #217)

- The scenario edit `mortgage_limit.<country>` takes points off the part of a home's value that banks may lend, from 0 to 25, until set again. Mortgages, house prices and banks' losses in a fall are then lower. It needs `section.housing` and `section.banks`.

### Changed: the labour and production steps run faster (#1832)

- The local goods of a province, the wage check and the monthly goods totals take much less time. No result changes: state hashes are the same.

### Added: the P3 gate passes (#171)

- Antonio passed it on 25 December 2026, on the full pack, with two known limits. The speed limit on payouts was cleared the next day (#1851). The figures are in `tests/perf/p3-gate.md`.

### Changed: payouts to owners run faster (#1832)

- Companies' payments into the profit pools and the loss write-off take about a sixth less time at 45 goods, and clearing the markets does a little less work. No result changes: state hashes are the same.

### Changed: shipping, pricing and payouts run faster (#1473)

- Each good's crossings between countries are stored by field and share what no good changes, and the pricing and payout steps do less work per market and payment. No result changes: state hashes are the same.

### Added: mortgages (RFC 0612, #217)

- With `section.housing` and `section.banks` on, households owe the mortgages of 2000, borrow more as their homes gain value, and default when homes are worth less than they were when the loans were made. Banks take the losses.
- The bank table `econ_banks` has a new column `mortgages`. Off by default; no golden moves. Snapshots of runs with banks on from earlier builds are refused.

### Added: house prices and home building (RFC 0611, #217)

- `section.housing` gives every province a house price that follows income, homes and mortgage rates, overshoots as prices do in United States cities, and drives how many homes enterprises build. It needs `section.investment_rule`.

### Added: a capital buffer for a country's banks (RFC 0610, #575)

- The scenario edit `capital_buffer.<country>` raises the capital that a country's banks must build, until it is released. Loans cost 0.16 points more for each point of buffer. It needs `section.banks`.

### Added: interest on public debt follows the central bank's rate (RFC 0609, #546)

- With `section.fiscal` and `section.monetary` on, the rate a government pays on its debt moves with its central bank's rate as old debt is replaced, 35% of the gap a year. Before, every government paid the rate of 2000 for the whole run.
- Off by default; no golden moves. Snapshots of runs with the fiscal system on from earlier builds are refused.

### Added: depositors run on weak banks (RFC 0608, #575)

- With `section.banks` on, a bank that has lost much of its capital may lose a fifth of its deposits. The central bank fills the gap, and with `section.capital` on the bank stops lending and renewing loans until its loans have shrunk by as much. Sound banks are not run.
- Off by default; no golden moves. Snapshots of runs with banks on from earlier builds are refused, and new ones carry the event log.

### Fixed: central banks no longer loosen in a calm run (RFC 0606, #1818)

- With `section.monetary` on, constant prices now count as inflation at the target. Before, every central bank saw inflation about 2 points under its target after a year and cut its rate for good, which made companies invest more without any shock.
- Off by default; no golden moves. Snapshots of runs with monetary policy on from earlier builds are refused.

### Added: interest rates move how many companies start (RFC 0605, #535)

- With `section.entry_exit` on, a higher real cost of capital lowers what a new company is worth, so fewer start. A short rise passes on in part, a lasting one in full.
- Off by default; no golden moves.

### Added: banks lose part of their loans in ordinary years (RFC 0603, #575)

- With `section.banks` on, banks lose 0.75% of their loans a year, as United States banks do on average, and more when more companies close (`section.entry_exit`). Before, they lost nothing until a company collapsed.
- Banks pay deposits back with money they cannot lend. Before, it stayed idle in the banks, and with yearly losses prices would have fallen 14% over ten calm years.
- Off by default; no golden moves.

### Added: companies refill their reserve of local services over months (RFC 0602, #1188)

- With `section.local_refill` on, a company that drew on its two-month reserve of utilities, construction or services orders 40% of the gap each month. Before, it ordered all of it at once, and local prices could jump by 30% a month for years. After a large border shock it moves price jumps from the first year to the second.
- Off by default; no golden moves.

### Fixed: local prices no longer swing when companies invest (RFC 0601, #1188)

- With `section.capital` on, companies kept a two-month stock of construction and services for their building projects and reordered all of it after any shortage, so local prices rose and fell every eight months. They now buy what the month's work uses.
- Off by default; no golden moves.

### Added: banks lose part of a loan when the borrower fails (RFC 0600, #535)

- With `section.banks` on, a bank that writes off a failed company's overdraft also loses 24% of the company's part of the term loan, the mean loss in 10,737 defaults. Before, it lost nothing on it.
- Off by default; no golden moves.

### Added: governments rescue banks that cannot write off their bad loans (RFC 0599, #575)

- With `section.banks` and `section.fiscal` on, a bank that has kept bad loans alive for twelve months gets the capital to write them off from its government, whose debt rises by it. Before, it could do so for ever.
- Off by default; no golden moves.

### Changed: investment follows output within a year (RFC 0598, ADR 1044, #1188)

- With `section.investment_rule` on, companies took over nine years to see half of a change in their country's output, because the rule borrowed the speed of inflation expectations. They now take in 60% of each quarter's news, the weight measured on professional forecasts. Off by default; no golden moves.

### Added: companies borrow for their investment (RFC 0597, #575)

- With `section.capital` and `section.banks` on, a company's loans follow the value of its buildings and machines. Households' deposits pay for them.
- Banks stop lending at their legal minimum capital. A company that cannot pay for its investment orders less the next quarter.
- On the test map with doubled border costs, prices are 24% up after ten years in place of 64%, since companies no longer invest on unlimited overdrafts. No golden moves.

### Changed: countries' capital no longer drifts towards a steady state (RFC 0596, ADR 1039, #1715)

- The initial drift moved each country's capital to a steady state read off its growth of 1995 to 2000. 29 of the test map's 32 states lost capital, Latvia 98% of it, and on the full pack Iraq kept 1/32,000. Tested on 1960 to 1990 origins, the rule doubles the error of assuming no change, and no variant does better than no change. It is removed; the drift of productivity stays. Runs with the drift on move; no golden does.

### Fixed: the long-run reference pays an export tax to the exporter (#1712)

- `ceteris explain --reference` gave the revenue of an `export_tax` edit to the importing country. The taxing country now gets it.
- On a calibrated pack it left a branch's export taxes out of the reference without saying so. It now uses them, and refuses them in the baseline as it does tariffs.
- Runs without an export tax are unchanged, and no golden moves.

### Fixed: the tariff comparison's reference has the model's wage floors (#1808)

- On a calibrated pack the reference set each province's wage floor from the wages before calibration. On the CI pack 169 of 1,340 provinces, most in Slovenia and Malta, sat at a floor above their own wage, with too few people in work. The model has no such floor.
- Both now take 0.47 of the calibrated wage, at the same base prices. The model's runs do not change, and no golden moves.

### Changed: central banks react to twelve months of inflation (RFC 0595, ADRs 1037 and 1038, #1188)

- With `section.monetary` on, a bank read one month's price change as if it lasted a year. Rates of some countries swung between 0% and 250% every month and moved their currencies by 20%, and two members of the rate-shock ensemble overflowed. The rule now reads the last twelve months, as Taylor (1993) defines it. No golden moves; monetary snapshots of older builds are refused.

### Fixed: the tariff comparison's reference solves an economy where a country loses its capital (RFC 0593, #1702)

- The full pack's growth drift takes 99.98% of Iraq's capital by month 204, and the reference stopped there. Rounding in sectors whose prices are almost all input cost stalled it.
- The labour of such sectors is now solved for directly. The economy and the tolerance are the same. No golden moves.

### Added: `section.markdowns` lets sellers cut the price of stock they cannot sell (RFC 0592, #985)

- A seller with more than twice the stock it needs lowers its price by up to 2.75% a month until it clears, the pace of US firms that ran down their stock in 2008.
- On the test map, border costs ten times higher no longer send prices and household debt up without limit. No golden moves.

### Added: banks short of capital charge more, and companies invest less (RFC 0591, #575)

- With `section.banks` on, a bank adds 16 basis points to its loan rate for each percentage point its capital is below target, the median estimate of the Basel Committee's models. Investment reads it with `section.investment_rule` on.
- On the test map, doubled border costs raise the rate by up to 1.6 points in the worst-hit country, whose investment orders fall by 2%.

### Changed: the population of a run is that of 1 January 2000 (RFC 0594, ADR 1036, #1695, #1703)

- `econ_cohorts` read WPP's 1 July 2000 counts, so a run started half a year too old and an ageing country's first year had too many deaths: 0.11 per 1000 on average in 31 countries. It now reads WPP's 1 January file. The tables move at the next full build.

### Changed: the next CI pack has no county table (#1764)

- `pack subset` leaves `counties.arrow` out, takes an earlier cut's copy away and drops geoBoundaries from the manifest: ten of its files are share-alike. The committed pack changes when it is next cut.

### Added: `section.entry_exit` lets firms open and close (RFC 0590, #535)

- Every quarter firms die, close when they no longer cover their fixed costs, or fail when their debt is written off. New ones enter where the return is above the cost of entry.
- More firms make a manufacturing industry more productive, at the elasticity that Bartelme and others (2025) estimate.
- On the test map, doubled border costs bring 5% more manufacturing firms in 15 years, and fewer firms in local services. No golden moves.

### Added: `section.banks` gives each country banks that bear its enterprises' losses (RFC 0589, #575)

- Enterprises pay interest on their loans, and what they cannot repay comes out of the banks' capital. Before, households paid for it at once as their owners.
- A bank writes bad loans off only as far as its capital stays above the 1988 Basel minimum, and rolls the rest over. On the test map, doubled border costs leave three countries with bad loans that take five to ten years to clear.
- It needs a pack with the `econ_banks` table, which no pack has yet. No golden moves.

### Changed: infrastructure spending buys construction and equipment (RFC 0588, #1793)

- With the fiscal system on, a government's infrastructure budget buys investment goods from its own account. Before, the money went to people, who spent it on consumption.
- On the test map, 3% of revenue more on infrastructure raises a country's construction by 4% and all its output by 1% within three years.
- With capital on, enterprises invest only the private part.

### Changed: with the fiscal system on, governments buy their own goods (RFC 0587, #1792)

- Health, education, defence and general services buy goods from the government's account. Pensions, social transfers and infrastructure still reach people as money. Before, all of it did, and people bought the government's goods for it.
- A scenario's `spending` edit now differs by category: 3% of revenue more on defence raises a country's sales by 2.3% within three years on the test map, the same on pensions by 2.1%.
- A `final_demand` edit on fuel no longer stops a run that has fuel taxes on.
- Only runs with `section.fiscal` change. No golden moves.

### Added: scenarios can change fuel taxes (RFC 0586, #1781)

- With `section.energy_policy` on, `energy_tax.<country>.1` sets a country's tax on refined fuels as a share of their price in 2000, or multiplies the tax in force. Below 0 it is a subsidy. `.0` is crude oil and gas, `.2` electricity.
- Buyers answer the price with tax, and the government keeps the receipts. No golden moves.

### Changed: with population on, money grows with the workforce (RFC 0585, #211)

- Each country's money grows every month with what its workforce adds to output. On fixed money a growing population meant years of falling prices, with people buying up to 2% less than they made.
- Over 25 years of births and ageing on the test world, wages and prices stay within 1% of the textbook equilibrium of the population at each date.
- Runs without population do not change.

### Added: `section.skills` and `section.sector_switching` split the labour market (RFC 0584, #733)

- `run --switch sector_switching`: each sector of a province has its own wage. Workers move to better paid sectors slowly, 22% of a sector in a year, so an import or demand shock costs its workers wages first and jobs there later.
- `run --switch skills`: graduates and other workers earn wages of their own, from two pack tables that a later build adds; without them the switch is refused by name.
- The wage grid, a side state that nothing read, is deleted. Off by default; no golden moves.

### Changed: with population on, people change the economy (RFC 0583, #1293)

- Every month opens by reading each group's labour force and head count off the cohorts, so births, ageing, schooling and migration change wages, output, spending per person and transfers.
- Potential output, which central banks read, moves with the labour force.
- Population stays off by default; runs without it do not change.

### Added: `section.energy_policy` switches the fuel taxes of 2000 on (RFC 0582, #629)

- `pack build` writes `econ_energy_wedges`: each country's fuel taxes less fuel subsidies over GDP, from pump prices, VAT and litres used. It is written once the two World Bank price files are in the cache (`scripts/fetch_table_sources.py`).
- `run --switch energy_policy` opens the government accounts with those taxes, paid by whoever buys fuel. They are part of the starting prices, so nothing moves on the switch itself. Off by default; no golden moves.

### Added: `section.settlement` switches rural, town and city populations on (RFC 0581, #732)

- `run --switch population --switch migration --switch settlement` splits each province's people into rural areas, towns and cities, and carries on the change of 1995 to 2000. People return to the country as often as censuses find in each region.
- `pack build` writes `econ_settlement` from the Joint Research Centre's population and settlement layers, when they are in the cache.
- Nothing reads the classes yet. Off by default; no golden moves.

### Added: `section.migration` switches migration on (RFC 0580, #730)

- `run --switch population --switch migration` moves people between provinces and countries. The first year reproduces the pack's flows, and after that they answer wages as strongly as published estimates say: a lasting 1% raise brings about 0.5% more arrivals after five years.
- `econ_migrants` also counts the moves inside each country, from censuses.
- A country has no cap on admissions unless a scenario sets one. Movers do not change wages yet (#1293). Off by default; no golden moves.

### Added: `pack build` writes the migrants table (RFC 0579, #1778)

- `econ_migrants`: for each pair of countries, how many people of one live in the other at the origin and how many move each year in the five years before it. - Written when the UN's migrant stock workbook and Abel and Cohen's flow file are in the cache (`scripts/fetch_table_sources.py`). No golden moves.

### Added: `pack build` writes the 2000 fiscal tables (RFC 0578, #1776)

- `econ_revenue`, `econ_fiscal` and `econ_spending`: each country's taxes by instrument, debt, balance, interest rate and spending by category over GDP, with a flag on every value that is not its own. They are written when the OECD, Eurostat, World Bank and military spending files are in the cache; `scripts/fetch_table_sources.py` downloads and pins them.
- `pack subset` combines them by the rules of ADRs 0891, 0893 and 0904 (`mean_by`, `mean_if`, `unrated_unless`).
- Defence spending no longer comes from WDI, whose series carries SIPRI's terms (ADR 0984).
- No pack changes until the files are fetched. No golden moves.

### Added: infrastructure spending builds public capital, which raises productivity (RFC 0577, #1775)

- With the fiscal system on, a `spending.<country>.5` edit moves the country's public capital by 7% of the gap a year, and productivity by the stock to the power 0.106 (ADRs 0977 to 0979). Doubling the share raises output 2.3% after four years on the fixture.
- Without that edit no number of a run changes. No golden moves.

### Added: `section.fiscal` opens government accounts from the pack (RFC 0576, #1651)

- `run --switch fiscal` sets each country's tax rates to meet its 2000 revenue on the run's own first month, with its spending shares and interest rate from three pack tables. The debt of 2000 follows with its holders' account (#1657). Without the tables, which the pack does not hold yet (#949), it is refused by name.
- It goes on last: a section switched on after it is refused (ADR 0976).
- No golden moves.

### Added: tax rates, spending shares and monthly transfers as scenario edits (RFC 0575, #1651)

- `tax_rate.<country>.<instrument>`, `spending.<country>.<category>` and `transfer.<country>` need the fiscal system, as `one_off` does; from a pack they wait for its tables (#949).
- Spending reads revenue at the rates the run started with, so a tax cut moves the deficit and not spending (ADR 0972).
- Fixed: a country that entered a currency union at another rate kept its standing purchases (`final_demand`) as amounts of its old money.
- No golden moves.

### Changed: each tax is paid by its own payer, and the budget is checked against the ledger (RFCs 0542, 0545 and 0574, #1657)

- With the fiscal system on: tariff and export-tax receipts go to the government instead of the rebate, excises come from pops by spending, and royalties from the producers of extractive goods on their sales (`Government::extractive`, ADR 0970). Seigniorage is zero and a rate on it is refused. These four were a head tax on a supplied base.
- Interest is charged on the debt at the start of the tick (ADR 0871). Spending shares and the interest rate are per country, and spending has eight categories (ADRs 0887 to 0889).
- The end of every tick checks each government's taxes, transfers and interest on the ledger against its budget, and its balance against the tick's postings (ADR 0873). Test: `government_budget_equals_its_ledger_postings_every_tick`.
- No golden moves: the fiscal system is off by default. Snapshots with it on take a new tag. The debt holders' account (ADRs 0869 and 0874) is not in this change, since it moves every golden.

### Added: HLW's quarterly model for the annual neutral-rate update (RFCs 0543, 0544 and 0573, #1314)

- `hlw.rs` runs Holston, Laubach and Williams' (2023) quarterly stage-3 filter, each country's bank from its own `Estimate` (parameters, trend growth, start covariance). `monetary::Quarters` builds the quarters from the bank's monthly output, price level and rate; the update runs a year's four quarters each January, and a broken peg restarts after the year's own quarters.
- Checked against an independent writing of the model (`docs/research/spikes/hlw-quarterly/reference.py`) to 1e-12 over 24 quarters. The update stays off until HLW's estimates are in the pack (#1677).
- RFC 0573 (ADR 0969): output before the origin lies on the bank's trend.
- The regime hazards' inflation is again that since the last January when the neutral-rate update is off; it read the whole run's.
- No golden moves. Snapshots with the update on change form; without it they are unchanged byte for byte.

### Fixed: a money scale made before a run opens survives a seek to its start (#1721)

- A snapshot carries the `MONEY_SCALE` postings that wait for the next tick, in a section written only while some do; stepping again from tick 0 gives the same journal, matrices and state. Other snapshots are unchanged byte for byte.
- RFC 0572 (ADRs 0967 and 0968) records two readings, code unchanged: the local chain caps labour at the targets and is not read again after rationing (`a_province_short_of_labour_holds_none_idle_while_local_stocks_last`), and ONE_OFF, gateway payments and the export-tax leg are split by cumulative shares. No golden moves.

### Added: Z13's price-specie flow on a world where Marshall-Lerner holds, reported (RFC 0541, #1643)

- `zoo_dynamics.rs` grades T1's rules, unchanged, on the zoo's two countries that both make every traded good; a test checks first that their import demand elasticities sum above 1 (15.95, against 0 on the two islands). Country 0 runs the deficit, the gap's half-life is 15 ticks and output stays above 0.95 of the twin; the gap changes sign 2 or 3 times where the rule allows one. Reported until P39 and P40 are fitted. No golden moves.

### Fixed: a shared currency's rate comes from its largest country's bank, reading the whole area (RFC 0571, ADRs 0965 and 0966, #1433)

- The bank was the currency's first country by index: American Samoa for the dollar on the full pack, so a United States rate shock moved no exchange rate (0.00000 over months 0 to 2 in the P5a gate run). It is now the largest country by base nominal GDP, in the currency layer and in `section.monetary` alike, and after a union entry the largest country left.
- A bank reads its currency area's price level, output and potential (`systems::observe_areas`). A currency with one country reads what it did. A union entry rescales the banks' remembered levels to the new membership.
- `rate_shock.<country>` is refused with `EditError::FollowsRate` where the country's bank pegs to or follows another; it moved nothing before.
- On the recut CI pack with Malta also on the dollar, the shock's effective rate at month 0 goes from 0 to +0.000784, against +0.000785 with the United States alone. `policy_shock_fx.rs` (ignored, needs a calibrated pack) splits the response into its three terms.
- `section.monetary`, `section.currencies` and `section.fx` are off by default and in every golden: no golden moves.

### Fixed: the refit-border test reads the current committed fit (#1768)

- `refit_border_ci` read `epsilon-71832ee.json`, whose theta_2 `calibrate` refuses since #1646, and failed in the nightly. It reads `epsilon-993bcdd.json`; the old file, which nothing else read, is removed.

### Changed: the carried split's residuals are bounded whatever the length of a run (RFC 0570, ADR 0964, #1729)

- Documentation and a test; the rule is unchanged. With `n` entries and carries summing to zero an entry stays within `H_n - 1` persons of its share, a bound that is reached and that no rule blind to the coming weights beats.

### Changed: new entrants to 15-19 carry their education split (RFC 0569, ADRs 0961 to 0963, #1723)

- `Cohorts::die_and_age` splits each month's exits of group 10-14 over the education levels by carried totals over a country's provinces, those reaching level 1 or above, then 2, then 3, in place of a largest remainder per (province, sex) that forgot what it rounded away. The new entry carries, six a province, start spread and follow the birth carries in the snapshot.
- On the CI pack over ten years (criteria fixed before the runs, one of them reset openly after the first): every country's entrants at each level within one person of expected, where Slovenia had 3,028 too few at level 1 and Italy a tenth of its 1,000 at level 3; the provinces' gaps sum to 3,231 persons against 88,026.
- System 220's month on the CI pack is as before. Population is off in every golden run: no golden moves.

### Changed: each econ table's lineage names the sources read for it, and FAOSTAT and the New York Fed are credited in their terms' forms (RFC 0568, ADRs 0959, 0960, #1737)

- `Cache::only_for` marks the files a builder reads for named tables; the manifest's `lineage` and an export's `NOTICE.txt` follow it. The pack hash and format are unchanged.

### Changed: the builder's rate gap compares the rates the kernel dies at (RFC 0567, ADR 0958, #1710)

- `econ_mortality`'s `rate_gap` and the build's log line take each age group's 2000 death rate as the kernel does, the education levels' Brass hazards times the group's `m / h` averaged over the 2000 cohorts, against WPP's `m`, in place of twelve times the monthly risk. `mortality::rate_gap` takes the national tables and their rows of ages 0 and 1.
- No run or criterion reads the figure. The column changes when a pack is next built.

### Changed: a country's deaths are split over age and sex first, and death and departure carries start spread (RFC 0566, ADRs 0955 to 0957, #1756)

- `Cohorts::die_and_age` shares each country's deaths of a month over its 44 (age group, sex) groups, then each group's over its cells by the new `rounding::carried_share`; the country total, the cell carries and the snapshot are as before.
- `rounding::spread_start` starts a run's death carries (`Cohorts::spread_carries`, called by `Cohorts::from_bands`) and departure carries (`Migration::spread_carries`) at evenly spread values that sum to zero in each group, instead of at zero. Exits and births keep the zero start: spreading them gained nothing (RFC 0566 D2). A member of a carried total that expects nothing takes nothing, so a province without mothers bears nobody.
- On the CI pack over five years (`deaths_fall_on_the_right_ages_and_provinces`, criteria fixed before the code): deaths at 0-14, 15-49, 50-69, 70-89 and 90+ within 2.2 persons of expected in six countries and ten small copies (limit 5; 266 in Slovenia before); the smaller half of the provinces 45 deaths short of 13,992 in Slovenia and 3 over 2,960 in Malta (limits 118 and 54; 205 and 118 short before); each year's CDR within 0.002 per 1000 of `f64` unscaled (0.108 in Malta before).
- Departures (`departures_leave_from_the_right_ages`): the first year's age gaps in Slovenia sum to 126 persons against 791 from zero at a leaving share of 0.0002 a month, and to 151 against 410 at 0.002. RFC 0562's ten-year limits hold (worst country LUX -0.0002%, worst pair EST to FIN +0.041%).
- System 220's month on the CI pack: 31 ms, as before (release without LTO, a shared 4-core host).
- Population and migration are off in every golden run: no golden moves.

### Changed: deaths, births and exits are carried totals one level above the cell (RFC 0563 D1 to D3, D5 to D7, ADRs 0934 to 0936, 0938 to 0940, #1743)

- `Cohorts::die_and_age` takes each country's deaths of a month as one `rounding::carried_total` over its cells, each expecting `N min(m / 12 + extra, 1)` and capped at its count, then the exits of each (country, age group, sex) as one over its (province, education) cells, each capped at its count less its deaths. `Cohorts::bear` takes the provinces' countries and shares each (country, sex)'s births over the provinces, with no cap. The entry split of 10-14 is as before.
- The age, death and birth carries are each member's exact cumulative flow less its integer one, no longer clamped; the layout of the snapshot is unchanged. A decode refuses a carry that is not finite, a column beyond `rounding::CARRY_LIMIT`, and birth carries beyond `2^53` persons in all.
- Rates that set a carried flow are held to their domain at step and decode, as #1747 does for migration: exit rates in [0, 12] a year, births a woman a month in [0, 1], rate factors finite and non-negative, death rates and added risks not negative or NaN (`min` read a NaN risk as everyone dying). The pack reader holds `exit_{sex}_{a}` to [0, 12] and the TFR to [0, 60].
- Against the same years in `f64` on the CI pack (`cdr_integer_against_float`, criteria 2 and 3 of ADR 0939, fixed before the code): Malta's 2000 CDR 7.977 per 1000 against 8.002 (6.801 before), Slovenia 9.607 against 9.617, Latvia 13.817 against 13.820, every other country within 0.001 (limit 0.05); the copies of five countries by 36 and by 100 within 0.141, Malta/36 the worst (limit 0.5). Reported, not held: years 2 and 3 are below `f64` in every small copy, Malta -0.108 and -0.074, Malta/36 -0.540 and -0.611, Latvia/100 -0.346 and -0.595.
- `mortality_wpp` passes a country whose CDR band holds no whole number of deaths at the whole number nearest the band (ADR 0940).
- System 220's month on the CI pack (1,340 provinces, release without LTO, one thread, a shared 4-core host): 30 ms against 17.6 ms before.
- Population is off in every golden run: no golden moves.

### Fixed: tariff and barrier edits refuse values that are no rate or no factor (#1692, #1718)

- A `tariff.*` edit at or below -1, not finite, or beyond the table's `f32` is refused with `EditError::OutOfRange` before anything changes, as `export_tax.*` is (ADR 0908); such a value made the duty factor `1 + t` zero, negative or not a number. An `ntb.*` edit is also refused when its factor overflows `f32`. Edits in range are unchanged, so no golden moves.
- A snapshot whose standing government purchases (ADR 0910) are negative, are not one amount per country and good, or have no government buyers in the pipeline fails with a decode error. The engine writes none.

### Changed: the carried split picks its units from a heap, every split unchanged (RFC 0563 fast stage, #1755)

- `rounding::carried_split_with` keeps the entries in a heap by residual, ties to the lower index, in place of a scan of every entry for each unit left after the floors: only the entry given a unit changes its residual, so the picks are the scan's. `the_heap_picks_what_the_scan_picks` and `the_kept_scratch_and_the_held_floor_change_no_split` hold allocations and carries to the scan bit for bit, for units short and units over, with ties and caps. The buffers are `rounding::Targets`.
- A split over 41,184 entries, Great Britain's cells on the CI pack, takes 5.2 ms against 1,995 ms; the migration step on the CI pack over two years takes 332 and 347 ms a tick against 369 and 376 ms at one thread, its printed tables identical (release without LTO, a shared 4-core host, back to back). It is what RFC 0563's deaths need, one split a country a month (#1743). No golden moves.

### Changed: each origin province's migration departures are one carried total over its cells (RFC 0563 D4, ADRs 0937 and 0938, #1742)

- `Migration::step` departs each origin `U = min(S, max(0, round(e + R)))`, `e = sum_c mu_move N_c (1 - s_oo)` on the pre-tick counts, `S` its persons and `R` the sum of its cells' departure carries, and shares `U` over its cells by `rounding::carried_split` with weights by expectation, each capped at its count; the destination split, the drawn allocation, the admissions and the moves after them are as before. Each origin still reads only its own state and stream, so the parallel loop over origins stays and the results do not depend on the thread count.
- New `rounding::carried_total`, the carried total of a group of members (`specs/pop/SPEC.md`, Equations, carried totals), for the departures now and the deaths, births and exits of RFC 0563 later.
- Carries (ADR 0938): `Migration::departure` holds each cell's exact cumulative departures less its integer ones, no longer clamped; an origin's carry is its cells' sum and is not stored. The snapshot layout is unchanged; a decode now refuses only a departure carry that is not finite (ADR 0933's [-0.5, 0.5] for departures is lifted).
- Bounds, from zero carries, held to ADR 0939 as fixed before the code: 1,000 members each expecting 0.001 a month, and six origins of 168 cells each at 0.001, stay within one half of their cumulative expectation every month for 120 months, where per-cell carries from zero would send nobody (0.12 a cell in the run); members whose caps bind keep the total's bound, the largest member deviation reported (D5's case 10). RFC 0563 D6 criterion 5 through the kernel (four provinces of 168 cells, exponential with mean 60 on a Philox stream, leave share 0.002): 474 departures against 474.5 exact, each province within one half, against 438 (-7.7%) with per-cell carries from zero on the same cells.
- On the CI pack over 10 years (`migration_rounding_meets_its_limits_on_the_ci_pack`, RFC 0562's limits unchanged; release, a shared 4-core host, back to back with main 97da4f2d): world departures +0.00000% (+0.00020% on main), Malta +0.0006% (+0.0282%), LTU to POL -0.0730% the worst of 66 country pairs (-0.0738%), cross-border flows by sex and education within 0.0123%; every origin's carry within one half, a cell's up to 0.9733; the step 389 ms a tick at one thread and 122 ms at four against 351 ms and 115 ms on main; output identical at 1, 3 and 4 threads. The test's carry check is now on each origin's sum.
- Population, migration and settlement are off in every golden run: no golden moves.
- `the_walk_matches_the_first_walk` also rounds a table of another shape on the reused buffer, and `a_reused_buffer_rounds_a_table_of_another_shape` rounds 40 x 16, 3 x 2, 7 x 11 and 40 x 16 on one buffer, each against the first walk on fresh buffers (review of #1741).

### Changed: migration's controlled rounding is faster, every draw and result unchanged (RFC 0562 fast stage, #1728)

- `rounding::Controlled` keeps each row's and each column's fractional entries as linked lists, so the walk's next step is a list's first or second instead of a scan, keeps the entries along the walk so a cycle is read off it, and divides in `u64` where the product fits. The walk, its cycles, its draws and the table are the same: `the_walk_matches_the_first_walk` checks steps, every `(alpha, beta)` and the table against the walk of #1725 kept in the tests.
- `Migration::step` runs its origins in parallel (rayon), each with its own departure and destination carries and its own stream, gathered in origin order; the admissions and the moves after them stay serial. `Migration::step` and `systems::migration` take `draws: impl Fn(usize) -> Stream + Sync`.
- On the CI pack over 10 years (`migration_rounding_meets_its_limits_on_the_ci_pack`, release, a shared 4-core host, back to back): the step takes 408 ms a tick at one thread and 129 ms at four, against 631 ms and 636 ms on main 4b33d6a2; every move, carry and count is bit-identical to main at 1 and 4 threads over the run (and at 1, 3 and 4 over two years), and the printed tables are unchanged. The rounding of the first tick's 1,333 tables takes 1.65e9 instructions against 2.73e9 (callgrind). N7 of RFC 0562 (at most twice the fix-up's 93 ms, one thread) is still not met at one thread. No golden moves.

### Changed: migration, admissions and settlement carry their margins and draw who goes where (RFC 0562, #1725)

- Departures (ADR 0928): `Migration::step` sends each (origin province, cell) `R = min(N, max(0, round(mu N (1 - s_oo) + k)))`, `round` half away from zero, with its departure carry `k` kept as the target less `R` held to [-0.5, 0.5]; the stay is implicit, no longer rounded. A reconsidering share above one can no longer take more than a cell holds.
- Destination totals (ADR 0929): the origin's departures are split over its destinations other than itself by `rounding::carried_split`, a largest remainder of the targets `U w_d + r_d - R w_d` with a carry per choice-set entry (the exact cumulative flow less the integer one); floors are never below zero, a surplus comes back only from a positive allocation, ties to the lowest index.
- Who goes where (ADR 0930): the (cell, destination) table `R_c C_d / U` is rounded by `rounding::Controlled`, unbiased controlled rounding in exact integer arithmetic, one integer draw per cycle step by rejection (`rounding::below`) from system 227's stream per (tick, origin), kind `migration::KIND` (`0x2271`). The system now draws: `systems::migration` takes the origin's stream, and `Migration::step` returns its `Moves`, each move and the net arrivals per province.
- Capped admissions (ADR 0931): `admission::ration` takes `admission::Carries`. Where a destination country's room binds, the room is the carried split of the entries' exact rationed admissions, each capped at its applications; the irregular total is `min(R, max(0, round(z R + k)))` of the rejected, carried per destination country, split over the entries capped at their rejected count; within each entry the admitted, irregular and staying persons are drawn back to its cells by the same controlled rounding, on the origin's stream after its own table. The entries rationed are those applying that month.
- Settlement (ADR 0932): `Settlement::step` departs each (province, class) with a carry and splits it over the other two classes with a carry per pair, returning the moves; `Settlement::sync_totals` is the carried split of the province total over its classes by their counts, equal weights for an empty province, every month; `Settlement::shares` gives the class logit.
- State (ADR 0933): `Migration` holds `departure`, `destination`, `admitted`, `irregular` and `irregular_total`, `Settlement` holds `departure`, `split` and `rescale`, all `f64` and zero at the start of a run, appended to the 227 and 229 snapshot sections; a decode refuses a carry column of the wrong length, a carry that is not finite, and a departure or irregular-total carry beyond one half. The snapshot format stays 3, as for RFC 0555's carries; the state hash of a run with migration or settlement on moves with the new fields.
- On the CI pack over 10 years at the stand-ins of `pop_rounding_bias.rs`, through the kernels: world departures +0.0002% of their exact flow (limit 0.001%), Malta +0.028% the worst country of at least 100,000 persons (0.05%), LTU to POL -0.074% the worst of 66 country pairs of at least 1,000 exact persons (0.1%), cross-border flows by sex and education within 0.012% (0.05%); `|r_d - R w_d|` at most 1.047 (#1729). The migration step takes 619 ms a tick (release, one thread; #1728). Migration and settlement are off in every golden run, so none moves.

### Added: export taxes, a money-stock scale, government purchases and fixed prices (RFC 0553, #1691)

- Export tax (ADR 0908): the Policy edit `export_tax.<exporter>.<importer>.<group>`, ad valorem on the origin price, above -1 (a negative value a subsidy), `set` only, sets `Wedges::export_tax` (the tariff's index, empty meaning 0). The crossing's duty is `(1 + t)(1 + x)`: `Crossing::inv_duty` is the share of what the importer pays that reaches the origin and the new `Crossing::inv_tariff` the share that is not tariff, so the importer's gateway pays the exporter's `p_o (1 + x)` and `Sourced::export_tax` holds what each origin gateway keeps. With a table, each gateway has two `EXPORT_TAX` legs with its country's rebate account (the tax out after its split, a subsidy in before it), which E4 pays out by population. Tariff and export-tax edits at one tick share one kernel rebuild, `tariff_inputs` carries them, and the snapshot writes the NTB and export-tax blocks only when an export tax is set. Refused: an index out of range, exporter equal to importer, a value not finite or at most -1, `mul`, a query.
- Money-stock scale (ADR 0909): the State edit `money_scale.<country>`, lambda finite and above 0, multiplies every balance of the currency the country uses but its mint's by lambda, exactly to the nearest minor unit ties to even (`exact::scale`), the mint paying each change under `MONEY_SCALE`, with each pop's `Consumption::after` and a pending one-off; the money anchor's base is taken first if not yet taken and never re-taken. `Ledger::begin_tick_carrying` keeps the scale's postings in the next tick's journal, and the sector matrices count them as other changes in volume (`TickMatrices::revalued`). Refused before anything changes: a country out of range, lambda not finite or not above 0, a scaled amount beyond its type, `mul`, a query.
- Government purchase (ADR 0910): the Policy edit `final_demand.<country>.<good>`, model money a month, finite, at least 0 and within the ledger, standing until set again; needs the fiscal system. At E3 the amount is split over the country's provinces by population and the government buys with the household class: a traded good through the sourcing of the ADR 0099 share, paying its destination market under `FINAL_DEMAND` for what is filled and consuming the units delivered (one pipeline buyer per province, opened at the first purchase), a local good at its posted price. `Government::final_demand` is written to the fiscal snapshot only when one is nonzero.
- Fixed prices (ADR 0911): the tick-0 switch edit `econ.fixed_prices` (`EconParams::fixed_prices`, ruled an instrument in `specs/SWITCHES.md`) holds every posted price, wage and pi^e (set to 0) and sets each enterprise's E1 labour target to its base-output share of `Q*` on its origin market, capped by labour supply and the input caps. Refused with the money anchor, frictionless settings or the rational-expectations storage switch, either order (`EditError::Excludes`). Written to the snapshot and digests only when on.
- Toy tests (`zoo_statics.rs`, pass numbers SMALL 0.02 and LARGE 0.10 as RFC 0553 fixes them): Z10 passes (the tariff-against-export-tax gap is 2.6e-6 and 3.6e-7 of the largest move at 1% and 10%) and Z17 passes (prices and wages within 6.3e-8 of ln lambda, real outcomes within 2.0e-6 of it, at lambda 1.01, 1.1 and 2). Z19 fails as fixed and is ignored with its reason: the purchase is money-financed and pops spend their whole balance, so nominal demand grows every tick and the labour supply binds from tick 5 at the 1% shock; it waits on an RFC (#1691).
- Every new table empty, no golden moves.

### Changed: the population kernel dies at life-table rates, ages every month and holds infants apart (RFC 0556, #1695, #1671)

- Age groups (ADR 0919): the kernel has 22, age 0, ages 1 to 4, the five-year bands 5-9 to 95-99 and 100 and over (`pop::N_AGE`, `OPEN`); the pack keeps its 21 bands (`N_BANDS`, `PACK_CELLS`, `band_of`, `age_of`). Every band constant keeps its ages: `CHILD_BANDS` 0..4, `FERT_BANDS` 4..11, `ENTRY_BAND` 3, `PROGRESS_BANDS` 4..8, `STUDENT_BANDS` 3..8, disease's working groups 4..14. `PackTables::cohorts` is by pack band; `Cohorts::from_bands` starts a run, each country's age-0 target by sex its 2000 births times `L_0` times the sex's share of 105 to 100, rounded and capped at its band-0 persons, apportioned over its provinces by their band-0 persons by largest remainder and held to each province's count.
- Deaths (ADR 0917): a cell's annual rate is the hazard `-12 ln(1 - q)` of its Brass monthly risk times its group's rate factor `m / h` of the national 2000 table (`Brass::factor`, `Brass::annual_rate`), the open group at `1 / e100`; a month takes `N m / 12` with RFC 0555's carry.
- Ageing (ADR 0918): every month, in system 220, each group below the open one moves `min(N - D, max(0, round(N x / 12 + g)))` to the next at its exit rate `l_{x+n} / L_x` (`pop::Ageing`), deaths and exits both on the month-start stock (`Cohorts::die_and_age`); 10-14's exits are split across levels on entry to 15-19 every month at the year's shares. The `u8` age residue is replaced by an `f64` age carry per cell, in equality by bit pattern and in the snapshot (a restore refuses a carry column of the wrong length or beyond one half, and exit rates not one per country). System 223 is now `education` (progression only, on the education tick). The snapshot format stays 3.
- Pack: `section.population` reads `econ_mortality`'s life-table columns (the entry below), `ceteris_econ_io::population::read` into `PackTables::life` (`pop::LifeTables`: factors, exits, births and `L_0`), each range-checked; a table with some of the columns and not others is refused naming the first missing.
- `section.population` is refused by name (`econ_mortality life-table columns (RFC 0556)`) on a pack without the columns; the committed CI pack has none until it is rebuilt owner-side, so `population_ci::population_switches_on_from_the_ci_pack` (and the `CETERIS_PACK` section-switch tests) wait for that rebuild. Population is off in every golden, so none moves.
- Tests: the kernel's year on a stationary life table gives its CDR within 1e-9 (4.6e-3 off with exits at a fixed share); a newborn cohort reaches ages 1 to 4 at the monthly flows' share; the start split; ageing moves at most one group a month; the age carry's half-person bound; zero mortality.

### Added: `econ_mortality` carries the life table's rates, exits, infant rows and births (RFC 0556 pack side, #1695)

- Reader: `read::wpp::read_infant_rows` reads WPP's rows of ages 0 and 1 by sex (`Infant`: `m_0`, `l_1`, `L_0`, `m_{1-4}`, `L_{1-4}`), the World's apart; `read::wpp::read_rates` reads an indicator column, `Births` in thousands.
- Builder (ADRs 0917 to 0920): `mortality::life` gives each kernel age group (0, 1 to 4, 5-9 .. 95-99, 100 and over) its rate factor `m / h` of the national 2000 table (h the hazard of its Brass monthly risk, the open group 1) and its exit rate `l_{x+n} / L_x`; where m is zero the factor is 1 and the exit `1 / n`. `econ_mortality` gains by sex `m_over_h_{sex}_{0..21}`, `exit_{sex}_{0..20}`, `m0`, `l1`, `big_l0`, `m1`, `big_l1`, and `births`. A `PARTS` country's rows of ages 0 and 1 are its parts' weighted by their persons of each sex (`country_infant`, ADR 0920); each country's births are those of the WPP rows its cohorts use times its share of their persons aged 0 to 4 (`births_share`). ADR 0898's identity check is unchanged. The World line takes the World's rows.
- CI subset: the rest of world's flows keep its members' deaths and exits by group (their rates weighted by persons in the group), its infant rows weighted by their births and its births summed; a pack without the columns is refused by name.

### Fixed: the reference follows a country whose output dies out (RFC 0559, #1702)

- `ceteris_reference::model::Model::near_shutdown`: the continuation reads a cell with less than a hundredth of its base employment as ln(MC(D) / p), price against marginal cost, in place of ln(D / Q). The root is the same; near the price where supply stops ln Q has no bound, and the step in t shrank with the distance to it. A point is accepted only when ln(D / Q) is within the tolerance in every market. The full pack stopped so on the way to month 204.

### Fixed: the tariff comparison's drifted reference is followed from the calibration's own equilibrium (#1702)

- `ceteris_reference::continuation` moves productivity, fixed factors and wage floors as well as the crossings' k, inv_loss and inv_duty, starts from a given first step, keeps a point's preconditioner for its corrector, and shortens the step where the predictor would leave a cell without output. `with_slack_floors` gives the economy whose exact root is a calibration's own prices and wages.
- `ceteris_compare::comparison::Experiment` replaces `solve_pair`: P3 gate item 6 and `ceteris explain --reference` solve each month's baseline from the last month's, and the branch from the baseline. The direct solve started from undrifted prices, which leave some cells without output once productivity has moved, and stuck there. Tolerance and pass criteria are unchanged.
- `the_reference_solves_at_every_month_read` (`p3_reference_ci.rs`, ignored) solves item 6's references alone, before a long full-pack run.

### Changed: the population kernel's monthly deaths and births carry their rounding remainders (RFC 0555, #1696)

- Mortality (ADR 0914): `Cohorts::die_with` rounds each (province, band, sex, education) cell on its own, `D = min(N, max(0, round(N min(q + extra, 1) + k)))` with k the cell's death carry and `round` half away from zero, and the carry keeps `clamp(N min(q + extra, 1) + k - D, -0.5, 0.5)`; an emptied cell keeps its carry, so a cell refilled by arrivals stays on its cumulative bound. The largest remainder split per (province, band) is gone for deaths, so a cell expecting under one half a month no longer records nothing all year: every cell's cumulative deaths stay within one half of their expectation, except across months where the cap or the zero floor binds.
- Fertility (ADR 0915): `Cohorts::bear` rounds each sex on its own, `max(0, round(B r_s + k_s))` with r_s the sex's share of 105 to 100 and k_s the province's birth carry of the sex, held to [-0.5, 0.5]; a small province's single monthly birth no longer goes to the male cell every month.
- State (ADR 0916): `Cohorts` holds `death_carry` (one `f64` per cell) and `birth_carry` (two per province), zero in `Cohorts::new` and `Cohorts::from_counts`, part of equality by bit pattern. The population snapshot section encodes them after the age residues; a restore refuses carries whose lengths do not fit the cohort layout or that lie beyond one half. The snapshot format stays 3, as for earlier changes to this section.
- On the CI pack's first year with `section.population` on, deaths go from 44,849,170 to 44,855,875 and births from 107,090,095 to 107,089,862 (7.27 and 17.36 per 1000 either way). Population is off in every golden, so none moves.

### Changed: each country's mortality is built on its own WPP 2000 table, with education levels that keep its 2000 deaths (RFC 0547, #1673)

- Pack builder (`ceteris_pack::econ::mortality`): each country's standard is its own WPP 2024 abridged table for 2000 by sex to 15 (ADR 0895), beta 1 and national alpha 0, and above 15 a reference table solved with the levels by education (ADR 0896): education 0 at alpha 0, education 1 to 3 at e15 gaps of 1, 3 and 5 years, and each edge from 20 to 100 placed so the 2000 cohorts' education mix dies at the national table's monthly risk in its band, iterated to a fixed point (levels within 1e-10). The build stops naming the country unless every band's risk is within 1e-9 relative and the e15 gaps within 1e-9 years (ADR 0898), and logs the largest `rate_gap` against WPP's mx. The fallbacks of ADRs 0734, 0735 and 0742 take the whole row, standard included; the World table is the last line. Education progression's survival (ADR 0720) uses each country's own standard. On a synthetic country the identities hold to 2.8e-13 and 2.3e-11 years in 7 rounds.
- Pack tables (ADR 0897): `econ_mortality_standard` is keyed (country, sex, age) with `l` and WPP's national `e`; `econ_mortality` has `rate_gap` in place of `residual`. The WPP life-table reader reads `mx` and `Lx` (band 0-4's rate joins rows 0 and 1-4) and `read_crude_death_rates` reads the indicators' CDR. The pack format stays 3: no ADR changes it for this, and ADR 0814's bump to 4 rides #1529's rebuild.
- CI subset: the rest of world's mortality is built by the builder's functions from its members' summed cohorts and person-weighted national monthly risks, so its 2000 deaths are theirs; its `rate_gap` is its members' largest. `config/subset_ci.toml` drops the `econ_mortality` mean rules, and a pack whose standard predates RFC 0547 is refused by name.
- Kernel and reader: `pop::Brass::std_l` and `PackTables::std_l` hold one standard per country; the population snapshot section stores them per country and a restore refuses a count other than the world's countries. The reader takes a standard keyed (sex, age) alone, which the committed CI pack holds until the owner-side build cuts it again, as every country's (marked shortcut, #1673). Population is off in every golden, so none moves.
- Tests: ADR 0898's criterion against WPP (CDR within 0.5 per 1000, e0 by sex within 0.5 years, bands 45-49 and 85-89 within 15% of mx) in `ceteris-calibrate/tests/mortality_wpp.rs`, run on each pack built with the new builder where the pinned WPP files are in the fetch cache, skipped otherwise.

### Changed: `section.population` turns mortality and education progression on, per country (#1653)

- Brass mortality is per country: `pop::Brass` holds the standard survivorship and one `CountryMortality` per country (slope, national level, level by education, e100 by sex), and bands 0-4 to 10-14 die at the national level whatever their education (ADR 0718), which `econ_mortality`'s `alpha` column now fills. `Cohorts::die_with`, `Demography::month_with` and the new `Demography::step_in` take each province's country; `Cohorts::die` and `Demography::step` keep every province in country 0 for the kernel outside a world. `CauseGroups::mortality` replaces `CauseGroups::brass`.
- `Progression.rate` is one table per country (`pop::ProgressionRates`) and `shares(c)` and `entry(c)` read country c's. `pop::toy` takes the number of countries.
- `section.population` builds mortality from `econ_mortality_standard` and `econ_mortality`, and progression from `econ_progression` with P164's elasticities at zero, the register's prior (marked shortcut, #209). In the CI pack's first year the switched-on crude birth rate is 17.36 per 1000 (17.84 before; the pack's fertility on the 2000 women gives 17.21) and the crude death rate 7.27 per 1000.
- The population snapshot section stores mortality and progression as one row per country; a restore refuses rows not one per country of the world. The section exists only with population on, so no golden moves. `specs/SWITCHES.md` rules the switch dated under #1293.

### Fixed: `scripts/flagship_score.sh` runs under macOS awk

- The two `printf` lines that ended in a bare `? :` (the pass and miss lines and the not-printed line) are parenthesised: the macOS awk (20200816) refused the program ("syntax error ... why == \"\" ? ..."), so a flagship run's scoring failed after all its steps had passed. Scores are unchanged.

### Added: `section.population` builds the population section from the pack (#729)

- The tick-0 switch edit `section.population` turns systems 223 and 220 on with each run province's `econ_cohorts` counts (age residues zero) and fertility at its country's `econ_fertility` TFR and mean age by education, tempo drift zero; a pack without `econ_cohorts` refuses it by name. Mortality and education progression stay off, a marked shortcut (#1653): their kernels hold one Brass level and one progression table for the whole run, where the pack's tables are per country. Labour supply still comes from the pack inputs (#1293). Off, every golden is unchanged: the tables are not in the inputs digest.
- `ceteris_econ_io::population::read` reads `econ_cohorts`, `econ_mortality_standard`, `econ_mortality`, `econ_fertility`, `econ_progression` and, where the pack has it, `econ_headship` into `EconInputs::population` (`pop::PackTables`), each at its key in order with its values range-checked. A run's provinces are the economy's: on the CI pack the 28,954 persons of pack provinces outside the economy are not carried, as their econ pops are not. `ceteris_geo::pack::u64s` reads a `u64` column.
- `specs/SWITCHES.md` rules the switch dated under #1653; wire-or-park counts 10 against the cap of three.

### Fixed: a snapshot whose education drivers do not have one entry per country is refused on restore (#1652 review)

- `EconWorld::restore` now requires every non-empty column of the education drivers (`pop::Drivers`) to have one entry per country of the world and returns a `DecodeError` naming the column otherwise; empty columns, a world before system 220 first adds a month, stay valid. A one-entry column in a world of two countries used to pass restore and panic at the next population step.

### Changed: education progression responds to income and education spending per country (#1647)

- System 223 now updates each country's progression response from the year just ended: real household income per person (E4 income deflated by the country's consumer price level) and, with fiscal on, real education spending per person in bands 10-14 to 30-34, each against the country's first-year value as its 2000 reference. Without fiscal the spending ratio stays 1. Each province's progression and entry split take its own country's response. The population snapshot section gains the drivers (sums, references and ratios). Population is not yet wired into runs (#729), so no run output or golden moves.

### Changed: good 2's fitted theta_2 is 8.9075 from flagship run-20261219T150318Z

- `GOOD2_THETA_FITTED` goes from 8.925084926004098 to 8.907480159099475, the theta_2 of the epsilon fit of run-20261219T150318Z (epsilon 0.39019, 9 evaluations, main 993bcdd8), saved as `crates/ceteris-calibrate/fits/epsilon-993bcdd.json`; `calibrate` refuses a saved fit whose theta_2 is not this constant. The default `GOOD2_THETA` and the fixture are untouched. The committed-fit test reads the new file. No golden in the workspace test run moves (the failures there are the same on main); runs on the pack take the new value through `TradeParams::fitted`. The earlier fit file stays for the refit-border test. Owner decision.

### Changed: pack reading and run output are their own crate, `ceteris-econ-io` (ADRs 0865 to 0867, #1462)

- `ceteris_econ::{pack, export, history, block_tables}` move to `ceteris_econ_io::`, with the calibration file reads (`ceteris_econ_io::calibration`, its `FORMAT` included), the reader of `econ_calib_distance*.arrow` (`ceteris_econ_io::distance::read_pair_distance`) and `Equilibrium::read`. `ceteris-econ` keeps the model and no longer depends on the Arrow crates; `Steady`, `Equilibrium` and `CURRENCY_DATE` (now `ceteris_econ::currency::CURRENCY_DATE`) stay there.
- The methods the I/O adds to model types keep their names as extension traits: `EconInputs::from_pack` and its kin need `use ceteris_econ_io::PackInputs`, `has_calibration`, `calibration_variant` and `calibrate` need `CalibrationFiles`, and `Equilibrium::read` needs `EquilibriumFile`. The pack-reading tests stay in `ceteris-econ` (`cargo test -p ceteris-econ --test golden`), which takes the new crate as a dev-dependency. Formats, hashes and run output are unchanged.

### Changed: inference and the speed estimates are their own crate, `ceteris-inference` (#1463)

- `ceteris_calibrate::{inference, face, rho, rho_panel, speeds, speed_series, speed_shocks, speed_search}` move to `ceteris_inference::`, with their tests and examples (`cargo test -p ceteris-inference`). `ceteris-calibrate` keeps the steady-state calibration, the epsilon and border fits, the benchmarks and the validation runs.

### Changed: the tariff comparison is its own crate, `ceteris-compare` (#1463)

- `ceteris_calibrate::compare` and `ceteris_calibrate::comparison` move to `ceteris_compare::compare` and `ceteris_compare::comparison`, with `p3_reference_ci` (`cargo test -p ceteris-compare --test p3_reference_ci`). The app depends on `ceteris-compare` and no longer names `ceteris-calibrate`. Three logarithms in the comparison now use the pure-Rust `libm` (ADR 0097), as the rest of that module did; readings can move in the last bits.

### Added: a halt of `ceteris run FILE` writes a repro bundle with the scenario file (ADR 0214, #1448)

- A member run of a scenario that halts (an invariant violation, a panic or the new `--inject-halt TICK`) writes `OUT/bundle/` with `bundle.txt` and a copy of the scenario as `scenario.toml`, and `ceteris replay` runs that copy again. The CLI keeps no log, so its bundles have no log tail.

### Changed: an origin pack in the sealed window builds only under the sealed-gate flag (ADRs 0107, 0846, #1573)

- `ceteris pack build --year Y` with Y from 2019 to 2024 is refused unless it is given `--sealed-gate NAME --date YYYY-MM-DD`, which writes the gate's changelog entry before the build, as `ceteris scorecard` does. The flag is refused for any other origin. `ceteris pack build --econ-only` on a pack whose origin is in the window needs the same flag, opened once the fetch cache and the pack's manifest check out.

### Changed: the scorecard takes ensembles from the 2019 and 2022 origins (RFC 0533, #1573)

- `ceteris_score::external::ORIGINS` is 2000, 2005, 2010, 2015, 2019 and 2022, so `ceteris scorecard` reads forecasts from the sealed window's origins; a file with any other origin is still refused.

### Added: central-bank policy rules at the 2019 and 2022 origins (RFC 0533, #1573)

- `policy_rules_2019.toml` (45 banks) and `policy_rules_2022.toml` (47) give each currency's inflation target in force on 1 January of the origin and its rule estimate. The inflation targeters are the IMF AREAER's (2018 and 2021 editions), each target read from the bank's or government's own document; the ECB and the SNB keep their numeric definitions and the Fed has its 2 percent goal (2012, revised 2020), the Bank of Japan its 2 percent target (2013). New targeters since 2010 (Russia, Ukraine, Kazakhstan, Moldova, Paraguay, the Dominican Republic, Costa Rica, Jamaica, Uganda; Kenya and Sri Lanka at 2022) take Taylor (1993); the 2010 file's estimates are reused, as no nearer current-inflation rule was read at source. The 2000 to 2010 files and their packs do not change.

### Added: disputed areas at the 2019 and 2022 origins (RFC 0533, RFC 0534, #1573)

- `disputed_2019.toml` and `disputed_2022.toml` list every Natural Earth disputed feature with its situation on 1 January of the origin. Crimea (held by Russia), the Donetsk and Luhansk entities and Abyei become areas Ukraine or Sudan and South Sudan claim; Scarborough Shoal is held by China; South Sudan takes up Sudan's Ilemi claim; Nicaragua drops out of the Bajo Nuevo and Serranilla claims after the 2012 ICJ judgment; Tiran and Sanafir (agreed Saudi in 2016) and the Dragonja strip (2017 award) leave the list. The 2000 to 2010 tables and their packs do not change.

### Changed: the US-China 2018 case is scored per unit of its Harberger scale (RFC 0532, ADRs 0842 to 0844, #1571)

- `us_china_2018_is_reported` prints the case's Harberger scale H (US imports from China over US income times the tariff change, `benchmark::harberger`) and, per unit of H, US welfare, the buyer loss on goods from China and the change in tariff revenue on them. `bands.toml` scores them in [-0.17, 0.30], [0.60, 2.40] and [0.41, 1.62]; `scripts/flagship_score.sh` reads the new line and voids the case on a log without it. The #684 record keeps its RFC 0350 verdict until the next full-pack run is read.

### Added: `ceteris scorecard`, the out-of-sample scorecard (#1486)

- `ceteris scorecard --ensembles FILE --source ID` scores the model's ensemble forecasts of GDP growth, inflation and unemployment (the long format of `ceteris_score::external`) against each country's and variable's held-out vintage file, opened through the register, and writes the report: per window and variable the pooled coverage of the 90% band (pass in [0.80, 0.97]), the median CRPS over the AR(1) benchmark's at horizon 1 (pass below 1), and the mean CRPS against first and latest release and the mean PIT, reported (PREREGISTRATION.md section 4). Report-only: a target that does not open, a year with no release and an AR(1) that cannot be fitted are miss rows. `ceteris-cli` is the first crate to depend on `ceteris-score`. No 1.0 origin reaches the sealed window at horizons 1 to 3 (#1567).

### Changed: the anchored block scale moves a_o, kappa_b and kappa_m together (RFC 0531, ADRs 0840, 0841, #1561)

- Under the money-anchored rule a block's gain scale multiplies the whole anchored step, not a_o alone. The calibration stores the block limit of kappa_b beside that of a_o (`good_block_limit_default`, `good_block_limit_frictionless`, calibration format 15, `MarketElasticity::good_limit`); a run caps kappa_b,g at m times the smallest of its good's cells, and kappa_m's scan starts from the joint scale times P177 at those caps, then checks every block at the run's gains. Packs need recalibrating at format 15. No fixture or CI-pack block has an anchored scale below 1, so no calibrated number or hash moves; the factor-shares test world, which has such blocks, now runs at kappa_m 0.0024 (default mode) where it ran at 0.076. The fixture with good 0's psi at 120, which stopped with no stable kappa_m, now calibrates.

### Added: `pack build --year` and config files dated by the origin (RFC 0518, ADR 0811, #226)

- `ceteris pack build --year Y` builds for origin Y in place of `pack.toml`'s `year`; the manifest records the configuration with Y and the default output is `data/packs/Y`. The build reads `borders_Y.toml`, `disputed_Y.toml` and `policy_rules_Y.toml` and stops naming any that is missing, with no fallback to 2000. Only the 2000 files exist, so other origins stop at the first missing file until their configs are written. `policy_rules.toml` is now `policy_rules_2000.toml` and the disputed field `in_2000` is `at_origin`. The 2000 build reads the same configuration, so no table or golden moves.

### Fixed: a branch forked earlier than its parent inherits the parent's state at its fork (#1518)

- `Scenario::edits_of` cuts each ancestor's edits at the earliest fork tick below it, not only at its own child's. A grandchild forked before its parent's fork no longer gets the root's edits between the two forks in the CLI while the workbench drops them; both now run the same log. `Workbench::with_replay` drops the snapshots taken under the previous replay.

### Changed: a member's seed drives its run, and an app branch is the CLI's member (RFC 0517, ADRs 0807 to 0810, #1453)

- An ensemble member's systems draw from its own seed (`EconWorld::try_sim_seeded`, `ensemble::member_sim`) in place of `systems::SEED`; a run that names no seed keeps `SEED`. With the regime hazards on, two members now draw different switches. The P2 tick draws nothing otherwise, so no state hash or golden moves.
- The app's workbench builds a branch as the CLI's member of the scenario's first seed: the register-prior draws, the replay events on every branch, and each tick's edits through `edit::apply_due` (`Workbench::with_replay`, `edit::workbench_apply`). `Workbench::new` takes a per-tick apply. `EconInputs::scenario_log` and `with_replay` build every log, and the app's effects, why and comparison jobs add replay's events as the CLI does. The branch view therefore shows that member's parameters, not the defaults.
- `SystemId::OFF_TICK` (id 0) names the fixed-seed draws made outside a run; `Schedule::new` refuses it. Draws are unchanged.

### Changed: the GP emulator's kernel is Matern 5/2 (RFC 0516, ADRs 0805, 0806, #1511)

- `ceteris_calibrate::inference::gp` uses a Matern 5/2 kernel in place of the squared exponential; box, starts and nugget unchanged. After the data state's start moved (#1506), the squared-exponential emulator covered 5 of 10 held-out toy-world runs within 2 sd, failing `emulator_variance_covers_held_out_toy_world_outputs` on main; with Matern 5/2, 10 of 10. The check's criterion is unchanged. The unit test `predicts_a_smooth_function_off_the_design` bounds each error by 0.04 (was 0.02); its coverage criterion is unchanged.

### Added: neural surrogates for history matching (RFC 0515, ADRs 0802 to 0804, #764)

- `ceteris_calibrate::inference::surrogate`: a deep ensemble of five Gaussian-head networks on the in-tree network, trained on the negative log likelihood; it predicts the mixture's mean and run variance, bit-identical on any thread count. `history::implausibility` and `history::wave` take any `Emulator`, the GP or the ensemble. New tool stream `SURROGATE` (0xC1DB). The GP stays the emulator within n <= 2000; the ensemble runs past it.

### BEHAVIOUR: the data state holds its input stocks at the order-up-to level (RFC 0513, ADR 0799, #1260)

- `EconWorld::start_data_state` creates (1 + COVER + L_k) months of base use of every input, L_k the lead at the data state's prices after the load's price refresh (0 for local goods), in place of one month; nothing is in flight, as before. With one month, tick 1 used the stocks, E3 ordered 2 + L_k months, and ADR 0266's cap cut labour while the orders were in transit: world unemployment 6.41% at tick 0 and 60.46% at tick 2 on the CI pack (frictionless), 7.35% at tick 2 on the fixture. Now frictionless unemployment stays at tick 0's on both fixtures (`data_state_start_keeps_unemployment_through_the_first_year`). The calibrated start is unchanged.
- Why the hashes move: the data state's tick-0 stocks change, so `tests/golden/p2-econ.txt` (from tick 0) and every P3 workbench line move; re-blessed with the owner's approval (2026-12-17). The rationing fixtures whose scenario was the one-month start set those stocks explicitly (`one_month_of_inputs`), so their expected values are unchanged.

### Changed: held-out files open only in the scorer (RFC 0512, ADRs 0796 to 0798, #741)

- `ceteris_score::files` names each file of an H or R validation source (WDI GDP at PPP, WID, ADB MRIO, HMD) and opens it through `heldout::open`, so the register, an H source's pre-registration and the pinned sha256 are checked on every read; `validation.toml`'s `read_by` for all four is `crates/ceteris-score/src/files.rs`.
- The real GDP and wealth proxy checks move from `ceteris-pack`'s `econ_build.rs` to `crates/ceteris-score/tests/econ_heldout.rs`, and the HMD checks to `crates/ceteris-score/tests/hmd_life_tables.rs`. The econ checks still score a scratch build of the econ tables by the current builder; their assertions are unchanged. A digest that differs from the pin now fails a check instead of being read.
- `check-sources` reports a held-out file whose `read_by` lies outside `crates/ceteris-score/src/`. The MAcMap-HS6 2001 tariffs and the Yotov sample have no holdout class and stay with calibration.
- Spec 19.3 lists `ceteris-score` in the crate tree.

### Added: the macro benchmarks' predictive distributions and the log score (RFC 0511, ADRs 0792 to 0795, #740)

- `ceteris_score::metrics::log_score` scores an ensemble by `-ln f(y)` from a variance-corrected Gaussian kernel density of its members (`bw.nrd` bandwidth; ADR 0792). `ceteris_score::predictive` holds `Normal` and `Mixture` with closed-form CRPS, log score, distribution function (the PIT) and central band. `ceteris_score::benchmark` fits the random walk, `ar1` and `Var1` (OLS with intercepts, Gaussian forecasts carrying the delta-method parameter term; ADR 0793), the `weo` Gaussian from the root mean square of past real-time WEO errors with `point_crps` beside it (ADR 0794), and the equal-weight `combination` (ADR 0795). Report-only, like the rest of the scorecard; nothing calls them yet.

### Changed: education progression runs before ageing on fitted rates, with the entry split into 15-19 (ADRs 0730, 0731, #1492)

- `Demography::year` (system 223) progresses education first, from the top level down in bands 15-19 to 30-34, then ages the cohorts, band 10-14's outflow at none entering 15-19 across levels with shares `1 - r1`, `r1 (1 - r2)`, `r1 r2 (1 - r3)`, `r1 r2 r3`, largest remainder. `Progression` holds `econ_progression`'s `rate_1..3` by sex and start band 10-14 to 30-34 in place of the older five-year `rho` by sex; the response f scales each rate and split share, capped at 1, and each band's three moves are rounded together by largest remainder. The kernel was the older one, run after ageing. Population is off in every run (#729), so no golden moves; a population snapshot's progression block grows from 6 to 30 values.

### Fixed: an unread ledger tally no longer halts a run (#1446)

- `Ledger::tally` is an `i128` on every account, as balances are held. A wide pool's tally of a tick's tracked flows (a country's gross dividend payout) passed `i64` while its balance did not, and halted the x10 run with `tally overflow` in the off, nu, st and eps0 settings. Tallies are per-tick scratch outside the state hash, so no golden moves. The runaway itself stays with #985.

### Added: the econ world's event log, written by the regime hazards (RFC 0509, #1484)

- `EconWorld` holds core's `EventLog` (`EconWorld::events`, ADR 0786). With the regime hazards on, system 230 logs each regime switch a bank makes: the tick, system 230, kind 1, the country and the class switched to (ADR 0787). The log is a tagged section closing the snapshot, written while a logging section is on or the log holds an event; restore refuses a logging world without it (ADR 0788). It has no switch of its own (ADR 0789). With the hazards off no byte changes and no golden moves. `Policy::switch_regimes` returns the switches it applied.

### BEHAVIOUR: the P2 pack golden gains the monetary table (#947)

- `tests/golden/p2-pack.txt` adds `econ_monetary.arrow` (sha256 9c13d81f...b39f676), built from wb-gem, the pinned Holston-Laubach-Williams workbook and `policy_rules.toml` (RFC 0474, ADRs 0683 to 0685), on a full `pack build` of main merged into this branch. Owner decision. No other table moved. The `ny-fed-hlw` source entry records the bank's Terms of Use (read 2026-12-16) and is no longer closed-source-only.

### BEHAVIOUR: the P2 pack golden gains the headship table (#949)

- `tests/golden/p2-pack.txt` adds `econ_headship.arrow` (sha256 15fa59ea...e14e641), built from the pinned Demographic Yearbook table 50 over WPP at main 49731fd3 (RFCs 0497, 0501, 0503, #1442): 63 economies with a record, men 40 to 44 between 0.337 and 0.955. Owner decision. No other table moved; the six `econ_calib*` digests are unchanged.

### Changed: the P5a policy-shock gate runs the investment rule (RFC 0502, #1188)

- `policy_shock::SECTIONS` adds `section.capital` and `section.investment_rule` after `section.fx` (ADR 0769), so the policy rate reaches demand through the cost of capital; on the full pack the gate configuration of ADR 0619 alone gave an output response of exactly zero. The exchange-rate criteria are kept: the effective rate is a mean of cross rates and does not depend on the numeraire (ADR 0770). The shock, windows and scoring are unchanged; the cause of the exchange-rate misses is #1433.

### Changed: a headship record with only all-ages households is used (RFC 0503, #949)

- A Demographic Yearbook table 50 record with households of all ages and no age groups from 15 up was named unusable and its country took its group's rates. It now gives the age and sex pattern of the nearest WPP group with records by sex, scaled so the country's heads over its own WPP persons equal its households, by sex where the record has rows by sex (ADR 0771). A record by age still comes first (ADR 0773). These economies keep their own level and borrow their shape from regional averages; the build log names each with its group's level, and the data test's floor of 50 counts them (ADR 0772). The owner-side check named 17 such economies beside 46 usable records, so the count is expected to clear 50 (unverified until the rebuild). The pack's headship table changes; rebuild after merge.

### Fixed: a both-sex headship rate is clamped after its split, and only a record with no rows by sex is pooled (RFC 0501, #949)

- A pooled band rate above 1 was clamped before the split, so the sex below the group mean lost its share; it is now split first and clamped after, as RFC 0501 D1 reads. A record whose rows by sex give no households is now unusable with that reason, instead of being read from its both-sex rows. The pack's headship table changes where either case occurs; rebuild after merge.

### Fixed: the 1,200-tick base no longer voids the x10 moments (#1386)

- `scripts/pack_validation_compare.py` voided every benchmark moment, the x10 ones included, when the 1,200-tick base was not stationary. The x10 moments run to 1,500 ticks and are judged on their own base: `x10 welfare / ACR` is void only when `base scorable x10` is not Ok, and `x10 ticks` and `x10 index` need no base.

### Added: the pack benchmark measures the border x10 row (RFC 0500, #1386)

- `border_x10_is_reported` runs the x10 shock to RFC 0350's 1,500 ticks (was 1,200) and, for a run that survives, prints the world price index's largest value over its tick-0 value across every tick (ADR 0765) and the median province-weighted welfare / ACR-IO ratio against the base at the same tick (ADR 0766). Both print at full precision, and the 1,500-tick base prints its own stationarity verdict (`base scorable x10`). `scripts/pack_validation_compare.py` reads both into the D3 table as `x10 index` and `x10 welfare / ACR`, the latter void when its base is not stationary. Report only: no gate or band changes, and the goldens are unchanged.

### Changed: a headship record with only both-sex rows is used (RFC 0501, #949)

- A Demographic Yearbook table 50 record with no rows by sex was named unusable and its country took its subregion's rates. It now gives its own both-sex rates by band, split by sex in the persons-weighted pattern of the nearest WPP group with records by sex, so each band keeps the record's households (ADR 0767). A record by sex still comes first (ADR 0768). The build log names each split country with its group's level. The owner-side check on the pinned table counted 44 usable records and 17 with only both-sex rows, so the count is expected to clear the floor of 50 (unverified until the rebuild); the 7 records without ages from 15 up stay unusable.

### Fixed: the settled class fit returns one state; rescore refuses a run without its own calibration (#1426)

- The epsilon class fit settled when a pass moved no class's s_c more than 10 `SCALE_TOL`, then returned the scales that pass left with the border fit and coefficients of the scales it began with. It now fits the border once more at the settled scales and returns that state: its nu and coefficients are the ones at the scales it returns. Returned scales are unchanged; the border fit's nu and the coefficients move by what 10 `SCALE_TOL` per class moves them. The RFC 0499 band is unchanged. `epsilon::model_coefficients` is public.
- `scripts/flagship.sh rescore` stops when the run never installed a calibration of its own (its fit or calibrate failed), where it scored the source pack's tables as the run's. A resume clears the run's calibration before it starts, and the run records the commit it calibrated at, which rescore reports.

### Fixed: a class fit read at another nu than it was fitted at is an error (RFC 0499, #1256)

- The epsilon class fit returns each class's distance coefficient at the border fit's nu. A class fitted to its data coefficient at an interior root now has to meet it there too: within `MET_REL`, or with the coefficient crossing the data's within 100 `SCALE_TOL` of the returned s_c. Otherwise the fit ends in `CalibrationError::ClassMismatch`, naming the class, the border fit's nu, the root's nu and the gap; before, the trial was returned. It happens where a group is met on its share's floor at the shifted target (#1212) and the class's own root solves the unshifted one: on the P2 fixture, group 3 made at nu 9.9 gave class 3 a coefficient of -41.18 against the data's -67.08. Classes capped by their share, at s_c 0 or 4, fitted through theta_2 or without a target are not checked. Fits that pass are unchanged.

### Changed: the exchange-rate premium is on the position over current nominal output (RFC 0498, #1403)

- System 231 scales P184 each tick by Y_c(t), the annual potential value added of the currency's
  countries at posted prices (`fx::nominal_output`), and takes the financier's balance in the
  currency's own units, so Gamma_c Q_c is the position as a share of the area's nominal output.
  Before, the scale was the base output Y_c(0) fixed when the rule opened, so a currency's
  inflation or growth raised the premium on the same real position, a redenomination by k
  multiplied it by k, and a union kept its host's base output after an entry. P184 stays 1.
- ### BEHAVIOUR: with `section.fx` on, rates differ from before wherever output prices or
  potential have left the data state, and after a union entry. A world settled to another
  equilibrium starts at that equilibrium's output. The rule is off by default; default runs and
  the goldens are unchanged.
- The currencies section of a snapshot takes its sixth version (the rule's state is P184, not a
  Gamma_c per currency): a checkpoint of a world with the currency layer on written before this
  change is refused.
- A closed financier position is at parity even where Y_c is so small that Gamma_c is past f64;
  before, it stopped the run with a NaN rate (#1420).
- A rate and an expectation both at the subnormal floor leave a positive expectation; before, the
  mean could round to zero and stop the run on the next tick (#1422).

### Fixed: an in-place `pack build --econ-only` rewrites the pack's manifest (#1410)

- Built in place (no `--out`), the econ-only build now writes the new econ table digests, the
  current fetched files, the lineage and the econ stats into `manifest.json`; the configuration,
  the other tables and the other stats stay as the full build wrote them. Before, the manifest kept
  the earlier build's, so `pack subset` could publish lineage without a newly read source.
- ### BEHAVIOUR: the pack hash (RFC 0383) of a pack whose econ tables were rebuilt in place now
  names the rebuilt tables, so a scenario pinned to the pack before such a rebuild is refused
  (ADR 0440) as it should have been.
- An `--out` directory that already holds another pack's `manifest.json` is refused. The pack's
  manifest is read and checked before any table is rewritten: another pack format, or a world
  source (`natural-earth`, `geoboundaries` and the rest the world tables read) recorded with other
  files than the cache pins, stops the build and asks for a full rebuild. The new manifest is
  written to a freshly created `manifest.json.part`, never through a file or link already there.
- The preflight also refuses a manifest whose configuration has no `year`, a source record without
  a string `source`, `name` or `sha256`, and a `manifest.json.part` left by an earlier build; a
  staged manifest the build created and could not move into place is removed (#1416).

### Fixed: the pack build checks every cached source against its pin before it reads (#1379)

- `pack build` and `pack build --econ-only` hash every cached file that `fetch.toml` and the
  county lock list and stop, naming each one, when a file has other bytes or size than its pin or
  has no pin. Before, a file already in the cache was read unchecked, so the manifest could record
  a source digest the build never read. `ceteris setup` replaces a wrong download.

### Changed: the CI pack is cut again, with rest of world's consolidated home share and the population tables (RFC 0490, #1383, #588)

- `tests/fixtures/pack-ci` is cut from the 2000 pack's econ tables rebuilt at main 8f627003: the
  rest of world's home share is now the consolidated ICIO share (`econ_use_by_origin.arrow`), and
  the fixture carries the new population tables (`econ_cohorts`, `econ_fertility`,
  `econ_mortality`, `econ_mortality_standard`, `econ_progression`). 32 countries, 25 tables, 9.9 MB of the 25 MB cap.
- ### BEHAVIOUR: `tests/golden/pack-ci.txt` (table digests) and `tests/golden/pack-ci-state.txt`
  (the small pack's state hashes at every snapshot, calibrated as `scripts/pack-ci.sh` does) are
  re-blessed for the new cut.
- ### BEHAVIOUR: `tests/golden/p1-pack.txt` and `tests/golden/p2-pack.txt` are re-blessed from a
  full `pack build` of the 2000 pack at main c4564b31 (owner decision, 2026-12-14). Against the
  2026-10-30 golden, every P1 table digest moves (`cells`, `chokepoints`, `counties`,
  `countries`, `edges`, `nodes`, `provinces`, `sea_zones`, `web/counties.fill`,
  `web/provinces.json`, the map tiles) and `web/disputed.fill` and `web/disputed.json` are new;
  p2-pack.txt moves with them (its econ tables and `gateways.arrow` read P1) and gains
  `econ_use_by_origin`, `econ_currencies`, `econ_cohorts`, `econ_fertility`, `econ_mortality`,
  `econ_mortality_standard` and `econ_progression`. The P1 builders changed after that bless
  without a re-bless (among them the English short names of the states #1150, the disputed areas
  of 2000 #850, the table lineage in the manifest #871 and the CodeRabbit scan fixes #1174); which
  change moves which table was not traced. The calibration tables in the pack are unchanged, so
  p2-pack.txt keeps their digests. The CI pack fixture is still cut from the previous P1 build.

### Changed: a block with no stable kappa_m names its mode (#1375)

- `block::nominal_limits` adds to "unstable at every gain scale" the block's radius at kappa_m
  0, with g_s 0 and with kappa_b 0. The storage expectation under the money-anchored rule is
  unchanged (the cell's whole step, RFC 0495) and is now held by two tests. No hash moves.

### Fixed: the exchange-rate rule's range at extreme positions (#1188, #1404 review)

- `fx::rate` takes the rate in logs where the premium factor exp(-Gamma_c Q_c) alone over- or
  underflows but the rate fits f64; elsewhere the product is unchanged.
- `fx::anchor` is the weighted mean (1 - decay) m + decay e, so a positive rate leaves a positive
  expectation; m + decay (e - m) could cancel to zero at decay near 1. The two forms differ in
  the last bits, so runs with `section.fx` on may move in the last digits; no golden runs it.
- `POLICY_SHOCK_SEEDS` refuses a repeated seed, which would count one draw as two members.

### BEHAVIOUR: the exchange-rate rule is positive at every position (RFC 0496, #1188)

- System 231 sets `e_c = m_c (1 + i_c) / (1 + i*) exp(-Gamma_c Q_c)` with Q_c the financier's
  balance at base parity, in place of ADR 0622's `m_c (1 + i_c) / (1 + i* + Gamma_c q_c e_c(t-1))`.
  The old form had a pole at Gamma_c Q_c = -(1 + i*) and revalued the position at each new rate,
  which carried a held short position to the pole: member seed 5 of the full-pack policy-shock
  gate run stopped there at tick 58 with a rate of -5.79 (main 939ad4d).
- The two rules agree to first order in Gamma_c Q_c only where i* = 0 and the last rate is at base
  parity; elsewhere ADR 0622's premium was smaller by the factor e_c(t-1) / (1 + i*). Runs with `section.fx` on
  move: on the fixture under the x10 border shock the largest change of a rate is 3.3% over the
  first year and 65% at tick 600 (the deficit currency, 0.085 against 0.243); with the transfer
  and foreign-owner flows of `p5_bop.rs`, 2.5% over 600 ticks. The rule is off by default, so no
  golden moves.
- #1399's stop stays only for a rate outside f64 (|Gamma_c Q_c| in the hundreds).
- `policy_rate_shock_has_plausible_signs_and_lags` takes `POLICY_SHOCK_SEEDS` (a comma list) to
  run chosen members.

### Fixed: the full econ build on the fetched 2000 inputs (RFC 0493, ADR 0742, #949)

- The WIC reconstruction reader takes the file's sex codes `m` and `f`; it stopped on the first
  row of the real file.
- Northern Cyprus and Somaliland, which have neither WPP rows nor a sovereign with them, share
  Cyprus's and Somalia's WPP 2000 rows by pack persons, so their cohorts, mortality and fertility
  come from those rows; the build stopped on them.

### Added: the small pack's own border fit and rest of world's consolidated home share (RFC 0490, ADRs 0736, 0737, #1383)

- `ceteris calibrate --epsilon-from FILE --refit-border` keeps the file's epsilon, ln d_0 and
  scale and fits border nu on the pack to its own ICIO shares instead of applying the file's nu.
  `scripts/pack_validation.sh` calibrates the small pack this way in the off, e1, e3 and st
  settings; the full pack's calibrations are unchanged.
- The econ build writes `econ_use_by_origin.arrow`: ICIO 2000 use by origin country for each
  pack country and traded good, among the pack countries that are ICIO economies.
- `pack subset` copies that table, summed over the countries it merges, and with the rule
  `home_share = "consolidated"` (now the CI config's) sets rest of world's `home_share` to its
  members' use from origins among its members over their total use, where it was the
  GDP-weighted mean of their own shares. Kept countries keep their shares. A full pack built
  before the table existed cannot be subset: rebuild it, then cut `tests/fixtures/pack-ci`
  again. The committed CI pack still holds the mean until that cut.

### Added: the headship table of the population pack (ADR 0721, RFC 0497, ADRs 0752 to 0756, #949)

- The econ build writes `econ_headship.arrow`: per country, band and sex, households per person
  `h` from UN Demographic Yearbook table 50 (`un-dyb`, the pinned
  `UNdata_DYB_table50_households.csv`) over WPP population of the census year, with `year` of
  the census and `fallback` where the rates are those of the country's WPP subregion, region or
  every record. Age groups of any width are read by their finest disjoint cover, one rate per
  group; the build log counts records, fallback levels, clamped bands and unusable records.
- The build stops before it writes anything when the table is not in the cache or is not the
  pinned file (the econ-only build at its own start),
  and by name on a country name (`config/dyb_names.toml`) or an age, sex or size label it
  cannot place.
- `pack subset` carries the table, the rest of world's rates the GDP-weighted means of its
  members' (CI config rule). A full pack built before the table existed cannot be subset:
  rebuild it first.

### Added: the education progression table of the population pack (ADRs 0720, 0730, 0731, #949)

- The econ build writes `econ_progression.arrow`: per country, sex and start band 10-14 to
  30-34, the five-year progression ratios of the Wittgenstein reconstruction's 1995 to 2000
  cohort change with survival by education removed (`rho_1..3`), and the yearly rates fitted so
  the ageing tick reproduces that change (`rate_1..3`; for band 10-14 the split of its outflow
  on entry to 15-19). A country outside the reconstruction takes its cohort donor's rows. The
  build log counts the ratios clamped to [0, 1] and the rates and entry shares left at a bound
  short of their target.
- `pack subset` copies the table, the rest of world's rows the GDP-weighted means of its
  members'. A full pack built before the table existed cannot be subset: rebuild it.

### Added: the mortality and cohort tables of the population pack (ADRs 0717, 0718, 0722, 0723, 0724, 0728, 0729, #949)

- The econ build writes `econ_mortality_standard.arrow`: WPP 2024's World abridged life table
  for 2000 by sex at ages 0, 5, ..., 100, survivors on radix 1 and life expectancy at each age.
  The build now needs `WPP2024_Life_Table_Abridged_Medium_1950-2023.csv.gz` in the fetch cache.
- The econ build writes `econ_mortality.arrow`: per country the Brass slope and level fitted
  on its WPP 2000 life tables at ages 5 to 85, both sexes, a level per education giving e15 gaps
  of 0, 1, 3 and 5 years around WPP's e15, and WPP's life expectancy at 100 by sex.
- The econ build writes `econ_cohorts.arrow`: persons by province, band, sex and education,
  scaled to WPP 2000. A pack country WPP does not list (ATC, CYN, SOL and the other
  territories) shares its sovereign's rows by pack persons; a country whose provinces have no
  persons splits evenly. The build now needs `WPP2024_PopulationByAge5GroupSex_Medium.csv.gz`.

### Added: the fertility table of the population pack (RFC 0491, ADRs 0719, 0738 to 0740, #949)

- The econ build writes `econ_fertility.arrow`: per country and education the 2000 TFR and mean
  age at childbearing. WPP's TFR is split by ratios to secondary of 1 + 0.85 w, 1 + 0.5 w, 1, 1
  and the mean age shifted by -2, -1, 0 and +1.5 years, both recentred on WPP's national values
  over the country's women aged 15 to 49. `tfr_estimated` and `mu_estimated` flag the tertiary
  ratio and the offsets. A country without women aged 15 to 49 takes the row of the country
  whose WPP rows it uses, else the World's. The build now needs
  `WPP2024_Demographic_Indicators_Medium.csv.gz` in the fetch cache.
- `pack subset` carries `econ_fertility`; the rest of world's rows are GDP-weighted means.

### Fixed: the province split of the cohorts rejects a negative pops weight (ADR 0729, #949)

- `econ_cohorts`: a province's econ pops weight that is negative or not finite now stops the
  build. Before, a level whose weights summed to zero or less fell back to persons and the bad
  weight was never checked.

### Changed: the policy rule reads an output gap (ADR 0686, #1319)

- With `section.monetary` on, each bank's Taylor-type rule now reads the log of its country's
  real value added over potential, value added at natural-rate employment, instead of log
  employment against the first month. The HLW filter reads log real value added. Runs with
  monetary policy off are unchanged.

### Fixed: thinning frees snapshots left by earlier runs (#1280)

- Over its budget, the branch store's thinning first deletes the chunks no snapshot of the
  workbench uses (left by an earlier app run, or by the workbench an edit or fork replaced), and
  widens other branches' snapshot intervals only when that is not enough. Before, those chunks
  were never counted or freed, so the store grew without bound.

### Added: the app asks before thinning a branch store over its budget (ADR 0212, #838)

- After a branch command leaves this build's store over the 20 GB run budget, the app names the branches it would thin, their widened snapshot intervals and the bytes freed, and applies it only on Thin. Not now puts it off until the app restarts. An applied widening, and the branch on show, survive the workbench rebuild after an edit or fork.

### Fixed: a new scenario has the default ensemble of 32 seeds (spec 14.1, #1249)

- `ceteris new` without `--seeds`, and a new document in the app, write seeds 1 to 32 (`ceteris_run::commands::default_seeds`, `DEFAULT_K`); before, they wrote one seed, so a default `ensemble` and its paired `effects` ran with K = 1 and degenerate intervals, sign masks and event probabilities.

### Fixed: a run refuses to read a date-keyed pack table after t0 (ADR 0241, #1248)

- `ceteris run` and every ensemble member check before stepping that no step reads a pack table keyed by calendar date (`ceteris_econ::systems::check_calendar_blind`, through `ceteris_run::check_table_read`). The one such table is the observed transfer path, read under S22's lab setting `ObservedPath`; a run under it fails with the table and tick named. Default runs are unchanged.

### Fixed: folding bulk legs no longer leaves sea paths the kernel refuses (#751)

- `EconInputs::fold_bulk_into_route_taus` drops the network's sea paths with its bulk legs; before, a world folded for an NTB or border shock on a sea-zoned pack panicked when its kernel was built. Such a world writes no `shipping_density.arrow`. `ensemble` writes the table zero-filled for every sea zone even at a horizon of 0, and removes a stale one when the network has no sea paths.

### Added: tonne-km per sea zone for the shipping-density observable (RFC 0466, ADRs 0654 to 0656, #751)

- `ensemble` writes `shipping_density.arrow` when the network comes from a pack: per member and sea zone (the pack's H3 resolution-1 zones), the tonne-km over the 12 ticks ending at the horizon on the sea and canal edges of the international crossings' least-cost paths. The table is keyed by zone, not province. Each crossing's path comes from the predecessor edges of the same Dijkstra that prices it (`Tree::pred`, `Tree::path_edges`, `Tree::sea_zone_km`). Domestic sea legs (#1271) and goods on their own iceberg paths (#1273) are marked shortcuts. The fit against AIS is P9's.

### Fixed: the NPE check refuses malformed summaries and powerless nulls (#1266)

- `Npe::check`, `Npe::sample_checked` and `Npe::sample` return an error for summaries that are not as many finite values as the training summaries; before, extra values were dropped unseen. `mmd::Null::new` refuses fewer than 20 shuffles, where no p-value can fall below 0.05.

### Added: NPE checks an observation against its simulations before drawing (RFC 0464, ADRs 0649 to 0651, #1103)

- `ceteris_calibrate::inference::mmd` tests whether summaries lie outside what the model produces, by the maximum mean discrepancy against simulated summaries (Schmitt et al. 2023, as the `sbi` package ships it). `Npe::null` builds the null once from the training summaries, noise included; `Npe::check` returns the p-value, flagged below `mmd::LEVEL` = 0.05; `Npe::sample_checked` refuses to draw for flagged summaries. On the toy, 8 of 200 observations from the model and all five points it cannot produce are flagged.

### Added: energy and variogram scores for joint forecasts (RFC 0463, ADRs 0647, 0648, #1108)

- `ceteris_score::metrics::energy_score` (fair ensemble estimator, the CRPS in one dimension) and `variogram_score` (order `VARIOGRAM_ORDER` = 0.5, caller's weights) score a joint forecast of several variables on one scale, such as a country's GDP growth, inflation and unemployment (spec 15.4). They are read side by side: the energy score sees location and barely dependence, the variogram score dependence and not a bias shared by every variable. Both are independent of member order.

### Fixed: the D3 table voids moments on an unsettled base, and the campaign never writes into the run's pack (#588)

- `scripts/pack_validation_compare.py` reads each run's `base scorable` line. A benchmark moment of a run whose base was not stationary, or did not print its stationarity, does not validate; its values stay in the table, as the flagship plan voids such a run.
- x10 survival is scored at RFC 0350's 1,500 ticks. The benchmark runs 1,200, so a run that ends short of the horizon is unmeasured, not validated. A panic or an error still counts as a failure.
- Counts (ACR wrong sign, x10 ticks) are held to band and sign agreement only: RFC 0353 asks the ranking of continuous moments.
- `scripts/pack_validation_compare.py` and `scripts/flagship_score.sh` read a line after libtest's `test NAME ... ` prefix, which a run on one test thread puts before a test's first output; before, that run's `base scorable` line went unread and voided every benchmark moment.
- `scripts/pack_validation.sh` copies the physical run pack (`pwd -P`) and refuses a symlinked copy, as `scripts/flagship.sh` does, so removing stale distance tables cannot touch the run.

### Added: small-pack goldens (RFC 0353 item 3, ADR 0372, #589)

- `tests/golden/pack-ci-state.txt` holds the state hash at every snapshot of a 120-tick frictionless run of the CI pack, calibrated as `scripts/pack-ci.sh` calibrates it (`--no-epsilon-fit`). They are a set of their own, apart from the full pack's goldens. `scripts/pack-ci.sh` checks them last in its bench part, report-only like the rest of the job until the window ends (#1237).
- `crates/ceteris-calibrate/tests/pack_ci_golden.rs` skips when `CETERIS_PACK` is unset or its source tables differ from `tests/golden/pack-ci.txt`. A move is a reviewed re-bless: `CETERIS_BLESS=1 CETERIS_PACK=<calibrated CI pack> cargo test --release -p ceteris-calibrate --test pack_ci_golden`. The hashes are the same at 1 and 4 threads.

### Added: `scripts/pack_validation.sh`, the RFC 0353 D3 campaign of the small pack against the full pack (#588)

- `scripts/pack_validation.sh RUN OUT` calibrates the full pack (from a flagship run) and the small pack (`tests/fixtures/pack-ci`) with the run's fit, then runs the export, H2 and benchmark on the six D3 settings: price anchor `off`, `e1`, `e3`, `P_NU` (`--no-border-fit`), `P_ST` (`--storage`) and epsilon off (`--no-epsilon-fit`, ADR 0272), each scored by `flagship_score.sh`. It runs detached; `status OUT` prints progress or the result.
- `python3 scripts/pack_validation_compare.py OUT` prints the pre-registered D3 table: per moment, whether the RFC 0350 verdicts agree in every setting, whether the small pack ranks the six settings as the full pack does (Spearman 1.0), whether any sign differs, and the largest small-minus-full gap of each validated moment (ADR 0372). The campaign needs the data cache, so it runs owner-side.

### Decided: the held-out H2 record is read by squared class z, and class 4 is the exempt miss (RFC 0369, ADRs 0652, 0653, #703)

- RFC 0369 is accepted. ADR 0272 D4's held-out ablation is read by the sum of squared class z with the pooled RFC 0350 band required (ADR 0652). Class 4's (fuels) gap is the exempt known miss of P179, held at its share root (ADR 0653). At the per-class fit 5dcc661, which the flagship rescore of run-20261202T185252Z used, classes 0 to 3 are within 2 s.e. and class 4 is outside; `per_class_fit_held_out_record_is_the_recorded_one` pins that record.

### Fixed: a gradient run carries a chain fill frozen above its balance (#854)

- Where a fill of the same-tick chain stops between 0 and 1 with output to spare, or the tight fills' Jacobian is singular, `local::fill_tangents` replays the passes that set the fills and carries the tangents through them: each step's root by the implicit function theorem at that step, each fixed point jointly, and each jump ahead as its cycle's affine map raised to the jump's cycles. It no longer panics there. The two-good case in `local::tests` and 3,000 random provinces (`fill_tangents_match_central_differences_on_random_provinces`) match central differences away from kinks. Fills and goldens are unchanged.

### Fixed: a class distance coefficient the flows do not identify is named, not matched (RFC 0462, ADRs 0644 to 0646, #1211)

- The epsilon class fit tests whether each class's PPML distance coefficient is identified: a flow below the half-ulp of the class's international total counts as zero, and ln distw must have a residual on the exporter and importer effects and contiguity, relative to its norm about its mean, above the row count times machine epsilon (ADR 0644). A class whose data coefficient is not identified, a class with no international flow among them, keeps the trial's s_c, is named in the progress and gets no held-out check (ADR 0645, #1224); a model coefficient that is not identified at a root, or at the bracket's top on a miss, is a named error (ADR 0646). On the #973 case the fit now ends with classes 0 to 3 at their truth and class 4 named. Identified classes are unchanged.

### Changed: under S24 local inputs bind by their weights in the same-tick chain (ADR 0579, #1024)

- Under S24 the local chain holds each user's level floor s' = 1 - phi (1 - s) beside its stock floor s: s' sets the user's output and its deficits through its other inputs, s its own draw, which is min(coef Y, b + F (coef cap - b)^+). A user short of a partly binding local input (construction and services for most users) runs on and uses it down to what its stock and fill give, as a traded input does under ADR 0578. The Leontief invariant reads min(coef Y, available) for local inputs under S24 too. Where output is left past every user's uncovered need, each user draws its uncovered need and then at most the rest of its bound b + F (coef cap - b)^+, so its whole draw stays within the bound, and the rest stays with the producer.
- With every phi 1, and with S24 off, the chain is the Leontief one bit for bit (`weights_of_one_leave_the_chain_as_under_leontief`); goldens unchanged. `local::Province::new`, `with_holdings` and `chain` take whether inputs are critical; `Province::with_phi` sets the weights.

### Changed: the energy wedge acts on one destination basis (RFC 0461, ADRs 0640 to 0643, #631)

- With the energy policy on (system 233, off by default), enterprises value their inputs at the buyer price, market price plus the wedge, as households already chose their goods (ADR 0640). Every buyer pays the wedge on the units it bought this tick: delivered units of traded orders, home and pipeline, and of local goods the E2 draws plus clearing purchases (ADR 0641). Imports pay it; exports no longer do.
- The amount per country and energy good is rounded half to even once and split over the buyers by their units, the parts adding up exactly (ADR 0642); it was charged on units the country's markets sold, rounded half away from zero and paid by planned units. The buyer index no longer truncates the wedge. Labour's wage floor stays on the market index (ADR 0643).
- Runs with the energy policy off are unchanged: hashes and goldens stand.

### Decided: S12 stays off, and the short-run level is filed against theta (RFC 0460, ADR 0637, ADR 0638, ADR 0639, #1140)

- The register now says what the code runs: 17.2 lists S12 (sourcing inertia), off by default, and P53's value is rho = 1 while it is off. The model's one-year trade elasticity on the full pack, 7.835 at instant adjustment against 15.7's band of [0.5, 1.5], is recorded against P01, which keeps its sources. No behaviour changes.

### Changed: under S12, sourcing inertia holds quantity weights and the buyer pays the target index (ADR 0633, ADR 0634, #1209)

- Under S12 a duty or transport change keeps each crossing's units and rescales its spending weight at once; the smoothed origin price is held at power -(theta + 1), and the delivered price index and buyer price read the long-run kernel at posted prices (`ceteris_trade::Sticky`). With S12 off, goldens and hashes are unchanged.

### Fixed: a border share target on the share's floor is met below the bracket's top (#973)

- The border fit meets a group whose share at the top of its nu bracket is within `MET_REL` (1e-6) of its target at share = target + `MET_REL` target (ADR 0635, RFC 0459), not at nu 10 or at a root on the floor, where nu is not identified and the scaling is marginal. The epsilon class fit's nu search settles on a floor met within `MET_REL` instead of failing as stalled (ADR 0636). On the fixture case of #973 the fit at epsilon 0.8 now ends in the class fit's typed verdict on class 4 instead of an unbalanced scaling; that class is not identified on its share's floor (#1211). Fits with no group within `MET_REL` of its floor are unchanged.

### Changed: block limits that fail at a run's parameters are an error, not a panic (#1197)

- `world::try_run_elasticity`, `world::check_run_limits`, `EconWorld::try_new`, `try_sim`, `try_set_params`, `try_set_trade_params` and `try_set_all_params` return a `BlockError` naming the block whose limits have no stable gain scale at the run's parameters (RFC 0448); the panicking forms stand. A failed measurement is not kept, and a world asked to move to such parameters keeps its own.
- An ensemble member whose draws fail returns `MemberError::Limits` when it runs, as an edit or invariant failure does; the limits measured ahead of the members no longer panic on it before any member runs. A parameter edit or the frictionless switch that fails returns `EditError::Limits` and is not applied. Runs that succeed are unchanged: hashes and goldens stand.

### Decided: sourcing inertia holds quantities, not expenditure shares (RFC 0458, ADR 0633, ADR 0634, #1033)

- Under S12, cross-border sourcing will hold the quantity weight of each source and the buyer will pay the long-run kernel's price index at posted prices, so a cost change, duty included, reaches the buyer at once and a tariff no longer moves the exporter's ex-tariff value one for one before sourcing moves. With sourcing frozen the model's year-of-change elasticity on the CI pack is 1.000 against BLP-N's 0.26, so RFC 0435's fit could not reach its target. Nothing changes while S12 is off; the code is #1209.

### Changed: one workbench request steps at most 1,800 ticks (RFC 0457, ADR 0632, #1180)

- `Workbench::at` stops with `RunError::ReplayBudget` after stepping 1,800 ticks in one request, counted across the branch and the ancestors it replays through, and names the branch being replayed (the requested branch or an ancestor) and its target tick (the request's tick or the fork tick). The snapshots it took stay, so asking again goes on from there. Before, a scenario whose branch forked at a far tick kept the app's branch host stepping until the app was quit. No tick is capped by date, and no hash or golden moves.

### Changed: the reference solver's fallback keeps an Anderson step only where the step shrinks (RFC 0456, ADR 0631, #1102)

- `solve::tatonnement` drops an accelerated iterate whose next step is larger, in the max-norm, than the plain step it replaced, and takes that plain step instead, keeping the Anderson history. On the fixture it converges from the data state and 40 perturbed starts in 84 iterations on average where it needed 102. It still does not converge on the CI pack, whose plain map does not contract; the baseline there comes from Newton (ADR 0599).

### Fixed: `flagship.sh rescore` checks the calibration format before it rotates a run's report (#1191)

- `scripts/flagship.sh rescore` reads the calibration format of the run's pack (the `format` in `econ_calib.arrow`'s calibration metadata) and stops with exit 2 before it renames any of the run's logs or `result.md` when the format is not the checkout's (`ceteris_econ::calibration::FORMAT`), naming both formats and pointing to `resume` or a checkout at the pack's format. Before, a rescore after a format bump moved the report aside and ended with a VOID `result.md`. The format gate in the loader is unchanged.

### BEHAVIOUR: the radius diagnostic scales the gains as the run applies them (#1193)

- The term shares, ablation radii and tick-length check of the stability radius (ADRs 0471, 0472) scale each price-rule gain together with its cap, and measure nothing again. Before, they edited the rule's parameters and measured every block limit again at the edited point. The half run then ran above half of each capped gain, and an ablation also moved the caps of the other terms. Under E3 on the CI pack, since #1183, the term shares also stopped with the nominal block limits unstable at every scale. On the CI pack the off rule's radius, term shares and ablations are unchanged, and its tick-length figure moves from 1.395 to 1.412. E3 now reports radius 1.0000 x/ 1.0007, with its traded origin term off at 1.0469.

### Changed: one record each for government debt and a central bank's reserves (RFC 0454, ADRs 0627 to 0630, #1198)

- The government's debt is minus its ledger account's balance and nothing else: the fiscal system's debt field and bond sheets are gone, interest is charged on the balance, and the end-of-tick check fails any non-fiscal flow into a government account. The fiscal snapshot section's tag changes; older snapshots with the fiscal system on are refused.
- A central bank's reserves are numeraire money in a ledger account per currency (`Currencies::reserve`), endowed with `EconWorld::with_reserves` under the new flow `RESERVES`. A peg's defence trades its currency against reserves at parity with both legs posted, and a defence the reserves do not cover sells what is left before floating. A defence or sale is paid only up to the reserve account's integer balance, and a trade whose either leg would exceed the transfer budget posts nothing; a snapshot naming a reserve account past the ledger is refused. `CentralBank` drops its reserves field; the monetary and currency sections' tags change.
- The ledger view values each state's reserves at the exchange rate and books the change as a revaluation (`TickMatrices::revalued`).

### Added: every state's sector matrices from the ledger, checked every tick (RFC 0453, ADRs 0623 to 0626, #1196)

- `ceteris_econ::sfc::LedgerView` derives each state's balance-sheet and transactions-flow matrices from the ledger and the tick's journal, in its currency's units, with a capital-transfers row for owners' loss cover. It holds no state: hashes and goldens are unchanged.
- The small-pack job's bench part checks that all 32 states close every tick, release and with the P5a sections on.

### BEHAVIOUR: a policy-rate rise appreciates the currency under the exchange-rate rule (RFC 0452, ADR 0622, #1190)

- System 231 now reads the two policy rates in the layer's convention (e_c numeraire per unit of c): `e_c = m_c (1 + i_c) / (1 + i* + Gamma_c Q_c)`. Before, the rates were swapped and a rise depreciated the currency on impact. Runs with monetary policy off, including ADR 0407's gate, are unchanged.

### BEHAVIOUR: the money-anchored rule caps kappa_m at its block limit (RFC 0448, ADRs 0613, 0614, #1052)

- Under the money-anchored rule (off by default) kappa_m (P177) has a block limit, each block's scale of P177 read as ADR 0598 reads a_o's; a run's kappa_m is P177 capped at P03d times the smallest limit of its mode, one value for every currency, and a_o's anchored limits and the anchored stock limits are measured at it. In the factor-shares test world three blocks were unstable at P177 (radius 1.016, stored as an infinite a_o limit) and now run at kappa_m 0.076, radius 0.991. On the calibrated fixture kappa_m runs at 0.116 (0.117 frictionless). No default run moves.
- The anchored limits are an error where the segment scan did not hold a block's scale and the map is unstable there, the scale 1 included; before, scale 1 skipped the check and the limit was infinite. The stock-flow rule's limits do the same since #1181, and at kappa_m 0 every limit of kappa_m is infinite.
- Calibration format 14 adds `nominal_block_limit_default` and `nominal_block_limit_frictionless` to `econ_calib_cells.arrow`. Packs calibrated at format 13 are refused: recalibrate (the full pack owner-side). `tests/golden/p2-fixture/calibration` is re-blessed at format 14: its anchored limits and anchored stock limits are measured at kappa_m 0.116 (0.117 frictionless).
- The inputs digest encodes the anchored rule's a_o and kappa_m block limits (the a_o limits had been left out since format 12), so a calibrated world's digest changes and a snapshot of a world differing only in them is refused.


### Added: P5a gate item 2 is pre-registered (RFC 0451, ADRs 0619 to 0621, #1099)

- The policy-rate shock of P5a gate item 2 is fixed before any gate run: P209 = 100 bp added to the United States' rule in run month 12, half-life P210 = 3 months, with currencies and fx on; over 48 months, output troughs at months 6 to 30 at a depth of 0.1 to 3% and is below baseline over months 6 to 24, the price level is below baseline over months 24 to 48, the effective exchange rate appreciates over months 0 to 2 and peaks by month 36, and real private credit is below baseline over months 12 to 36. Signs are read on the 90% interval of the window mean over 32 members.
- `ceteris_calibrate::policy_shock::score` scores paired responses against those criteria. A run without private loans does not meet the credit criterion. Model behaviour is unchanged.

### Added: a policy-rate shock edit and its measurement (ADR 0619, #1188)

- A Policy edit `rate_shock.<country>` adds a decaying shock to that country's policy rule from the edit's month, carried to its pegs and union members; it needs `section.monetary` and survives a snapshot.
- `ceteris_calibrate::policy_shock::measure` runs the paired baseline and shock branches and returns the output, price level and trade-weighted exchange rate responses over 48 months.

### Added: capital by asset class, switched on from a run (RFC 0450, ADRs 0617, 0618, #534)

- The tick-0 edit `section.capital` switches capital on with two asset classes per enterprise: structures, built from the `Construction` good over P204 = 3 stages and P205 = 24 months at 2% a year, and equipment, built from every other good over P206 = 1 stage and P207 = 6 months at 15% a year (P10), with no permit lag (P208 = 0; the Doing Business lag is a marked shortcut, #1186). Each enterprise's order is split by the cost of each class's goods at switch-on buyer prices; each class fills from its own goods, and production reads the summed stock. The edit is refused on a world with no `Construction` good or no investment demand (`EditError::NoInvestment`). Runs that do not switch it on are unchanged.
- `Capital` gains `classes`, and its snapshot section writes the class count; `Capital::steady_state` takes one `Schedule` per class and `EconWorld::open_capital_classes` builds the classes. With one class the pipeline is RFC 0449's, bit for bit.
- On the calibrated CI pack, over ten years the switch keeps sampled real output at 0.9975 to 1.0078 of the switch off (the largest gap +0.78% at tick 2, within 0.26% from tick 24) and the sum of posted prices within +2.9% (`capital_drift_is_measured`, run by hand). ADR 0353's count of kernels without a path from a run drops by one (#1094).

### Changed: capital buys its goods, and pops save the investment share (RFC 0449, ADRs 0615, 0616, #534)

- With the capital switch on, enterprises buy their pipeline's goods through their input orders and pay from their own cash; system 234 draws what the stages need from their stock and fills by the scarcest good (`investment::fill`), so capital no longer appears from nothing. Pops keep their investment share unspent as saving; household and government demand are not rescaled.
- `EconWorld::open_capital` orders, per country, the investment shares times the pops' money plus this tick's wages, split over enterprises by base gross operating surplus, each with its goods mix at the buyer prices of its province (`capital_orders`). `Capital::from_gfcf` and `Capital::step` are gone; `Capital::invest` and `Capital::need` take their place. The capital snapshot section appends each enterprise's mix. On the toy world real output stays within 0.3% of the switch off over 20 years and posted prices within 2.4%. Off by default, so no golden moves.

### Added: currencies and exchange rates can be switched on from a run (RFC 0413, ADRs 0525 to 0527, #734)

- The pack has a new table, `econ_currencies.arrow`: each country's ISO 4217 currencies with the dates they were in use, from the curated `crates/ceteris-pack/config/currencies.toml` (SIX's current and historic ISO 4217 lists, the ECB and the CFA franc and Eastern Caribbean unions). The build refuses a pack country the file does not list. The CI pack gives its rest of world a currency of its own.
- The tick-0 edits `section.currencies` and `section.fx` switch the currency layer and the exchange-rate rule on from a run, with each country's currency of 2000-01-01 and P184 = 1, P185 = 12 months. `section.currencies` without the table, and `section.fx` before `section.currencies`, are refused. Runs that switch neither are unchanged. A full pack takes the table at its next `pack build`.

### Added: the app compares a tariff branch with the equilibrium model (ADRs 0584, 0608, #1147)

- The Branches panel offers "Compare this branch" for a branch that sets one tariff of its own against its parent. The comparison runs in the background through the code `ceteris explain --reference` runs (`ceteris_calibrate::compare`), and the panel shows each outcome's verdict at the graded horizon (agrees, or flagged in the accent colour), the graded date and whether the cap was reached unsettled, and the verdict at the ten-year mark, "still adjusting" where ADR 0608 puts it. Its verdicts are the `reference_comparison` rows of the same run; there is no headline score. The CLI's printed lines and tables are byte-identical to before.

### Fixed: a `trade.theta_scale` edit must be finite and positive (#1170)

- The edit path refuses a `trade.theta_scale` (P150) edit, set or multiply, whose result is not finite and above 0, with `OutOfRange`, as it refuses a negative `trade.border_nu.<good>`. The dark distance cost divides epsilon by the scaled theta (#1154), so a scale of 0 gave a NaN crossing loss. Ensemble draws go through the same check. Runs at valid scales do not change.

### Changed: block limits are measured faster, with the same results (RFC 0447, ADR 0612, #1090)

- Each block stability decision is first screened by 60 Arnoldi steps: a map whose largest Ritz value is at most 1 + P157 - 0.015 is stable, and every other map is measured by the 4,000-tick power measurement as before. The limits are unchanged; on the CI pack the limits at the defaults are measured in 4.35 s against 90.2 s (default mode) and 6.83 s against 48.1 s (frictionless), and eight ensemble members measure theirs and run a tick in 465 s against 1,145 s, with identical state hashes.

### Fixed: the dark distance cost keeps elasticity epsilon at any theta scale (#1151)

- The kernel builds the ADR 0272 dark factor at its own theta (P01 times P150), so the trade elasticity to it is epsilon whatever the theta scale, as RFC 0272 decided and as the reference model already computed. At a scale s it was epsilon times s. Outputs at the default scale 1 are bit-identical; a scenario that edits `theta_scale` on a network with the dark cost changes.

### Changed: states carry their English short names of 2000 (ADR 0143, W7, #1100)

- The pack names a state, as a country or a sovereign, by its English short name of 1 January 2000 where Natural Earth's name is a later rename or a long form: Czech Republic, Swaziland, Macedonia, Turkey, Cape Verde, East Timor, Yugoslavia, United States, Tanzania, Bahamas, Micronesia, Hong Kong and Macao (`borders_2000.toml` `[names]`, Unicode CLDR's English forms). The map labels and the inspector read these names. A full pack takes them at its next build and the CI pack at its next regeneration; until then the CI pack still shows Czechia and United States of America. `every_state_has_a_short_name` checks that every state has a name other than its bare code, and that a built pack shows no name taken after 2000.

### Added: `explain --reference` writes the comparison as `reference_comparison.arrow` (RFC 0445, ADR 0609, #1028)

- `workbench/v1` gains the table `reference_comparison`: one row per outcome, horizon and month (`last_tick`, `two_year`, `predecessor`, `checkpoint`, `ten_year`, then `graded`, or `cap_unsettled` when the cap was reached unsettled) with branch, baseline, month, the simulated mean paired effect and its 90% CRN interval, the reference effect and ADR 0584's verdict (`agrees`, `flagged`; `still_adjusting` on the ten-year row of an outcome that agrees only at the graded horizon, ADR 0608). `comparison::rows` builds it and the CLI writes it; the app will read the same rows when it shows the flag (#1147). No existing table changes.

### BEHAVIOUR: a fitted pack's stored block limits are measured at its fitted theta (#1051)

- The calibration measures the stored price, anchored and stock limits from a block map built at the inputs' own theta (P01 times P150 as exported), where it used the default theta. The money-anchored rule's gain reads theta (ADR 0575), so on a fitted pack, which runs at good 2's fitted theta (P01, 8.966), the stored anchored limits did not match the run's own measurement at the calibration point and a calibrated run re-measured them. A fitted pack's stored limits move when it is recalibrated; the fixture's do not, as it runs at the default theta, and no golden moves. `run_limits.rs` checks on the CI pack that the run reproduces the stored limits bit for bit; without the fix it fails on the anchored limit of mode 0.

### Fixed: `explain --reference` checks its tariff pair and reports the wage floor (#1141)

- `ceteris explain --reference` refuses, before any member runs, a tariff whose importer or exporter is not a country of the inputs or whose group holds no traded good (`comparison::Pair::check`), where an out-of-range country panicked and an untraded group gave no importer price. It prints each reference equilibrium's provinces at the wage floor (ADR 0585) as `wage floor MONTH: baseline N branch N provinces`, on the cold path too (`comparison::floor_count`). `NOTICE.txt` is written with the channel shares, before the reference is solved.
- The members run to the last checkpoint whatever `--ticks` is; only a branch whose ten-year checkpoint overflows the month counter is refused.

### Fixed: `explain --reference` compares the gate's outcomes over the price index (#1136)

- `ceteris explain --reference` compares the gate's outcomes (ADR 0581) for the importer, exporter and tariff group of the branch's own tariff edits, named `importer_output`, `exporter_output`, `exporter_to_importer_flow`, `importer_price` and `mean_wage` (`comparison::PAIR_OUTCOMES`), each over the world price index of its own state, where it compared the nominal world price index and mean wage. On a calibrated pack the reference is solved at the calibration's own point by `comparison::solve_pair`, as the gate solves it, where the run's export left out the calibrated value-added shares. It needs exactly one such pair, and on a calibrated pack a baseline that leaves tariffs and non-tariff barriers as they are.
- The channel shares are written before the reference is solved, the members' last run month is printed first, and a checkpoint origin past the last run month is an error.

### Changed: the tariff comparison is graded at the settled horizon (RFC 0441, ADRs 0606 to 0608, #1134)

- `comparison::grade` reads the comparison at the ten-year checkpoint (P195 months after the branch's last edit, or its fork tick), then every P200 = 60 months, with the checkpoint P200 months before it read for the test only, and grades at the first checkpoint where every outcome has settled: its ratio to the reference effect moved by at most P201 = 0.03125 and lies at least P202 = 1.54 times that move from each band edge, or, with a zero reference effect, ADR 0584's verdict repeats. An unsettled comparison is graded at run month P203 = 504 and says so. `Graded::still_adjusting` marks an outcome that agrees at the graded horizon but not at ten years.
- `ensemble::run_pair_at` runs the members once to the last month read and reads them at each; `run_pair_path` shares its loop.
- `p3_reference_ci` reads the short run (month 48) and every checkpoint from month 84, solving the reference at each, and asserts ADR 0584's test at the graded horizon. `ceteris explain --reference` keeps its reading at `--ticks` and adds `two-year`, `checkpoint` and `graded` lines.

### Changed: labour builds each province's local chain once a tick (bit-identical, #1092)

- `local_caps` sets the capped outputs of a `local::Province` built once per province from the tick's ledger (`Province::set_cap`), where it rebuilt the coefficients, stocks and producers on each of the slope's calls. On the 45-goods fixture `local_caps` takes 13.4% fewer instructions a call and labour 6.5% fewer (callgrind); the goldens do not move.

### Faster: the block measurement reads its demand and route terms as compact runs (#1121)

- `Block`'s tick reads the demand terms as runs of one ordering cell and the routes as runs of one slot, in `u32` and `f64` arrays, each sum keeping its registers across the run. The terms are added in the order the block lists them, so every radius is the same bits: the CI pack's calibration tables are byte-identical to main's. On the CI pack (4 threads, this cloud host, 2026-12-09) `ceteris calibrate --no-epsilon-fit` takes 571 s instead of 1,326 s (2,092 s of CPU instead of 5,088 s); its block limits take 523 s instead of 1,272 s. A run's own limit measurement (ADR 0596, gate item 6) uses the same tick.

### BEHAVIOUR: a run off the calibration's parameters measures its blocks' limits at its own (RFCs 0438, 0439, ADRs 0596 to 0598, #1047, #1050, #1039)

- Calibration format 13 adds the block map: each coupled block's terms that do not depend on the parameters its limits are measured at, in twelve `econ_calib_block_*.arrow` tables (`ceteris_econ::block_tables`). The map, the radius and the bisection move from `ceteris-calibrate` to `ceteris_econ::block`; the calibration measures its stored limits from the map, bit for bit as before (the fixture's six tables differ only in the format).
- A run whose kappa1 (P03a), P03d, eta (P41), wage gains (P39, P40), mode or anchor gains differ from the calibration's measures its block limits at its own parameters by ADR 0267's rule (`world::run_elasticity`), once per parameter set in a process: the price limit always, the anchored limit under the money-anchored rule, the stock limit where kappa2 > 0. At the calibration's parameters the stored limits are read, so the goldens do not move. Ensembles that draw P03a, P03d, P39 or P41 move: on the CI pack C4 member 3's blocks are stable at its draws (`run_limits.rs`).
- A block's gain scale (ADR 0267) is kept only where the map is stable on 16 equal steps from the run's gains up to the edge the bisection finds, else the edge is searched again below the first unstable step, or kept where no lower edge holds (a block unstable at small gains, #1052) (ADR 0598): at member 3's draws one block's stable range is not one interval and the bisection put the run inside the unstable band (radius 1.0041, #1050); now every block is at most 1.0018. At the defaults the stored limits do not change. The measurement costs 16 more radius passes per block: on the CI pack (4 cores) a run's price limits take 160 to 630 s per parameter set.
- The money-anchored rule's kappa_b cap the limits are measured at has one definition, `block::anchored_good_gains`, for the calibration and a run.
- Households' demand derivatives in the block map (spending per log income and per log price, `econ_calib_block_households`, `econ_calib_block_household_prices`) come from `ceteris_reference::demand::elasticities`, exact, not from central differences of step 1e-5: the differences kept only their inputs' precision over the step, so another machine's calibration missed the fixture's by 3.0e-8 (tolerance 1e-9). The two tables move by up to 1.8e-8 relative; every stored limit is bit for bit as before. A test checks the elasticities against central differences of the shares (within 1e-9; 3.8e-11 on its world).
- The calibration measures its four block limits (block and anchored, each mode), then its four stock limits, in parallel, and `Block` measures its segment steps (ADR 0598) and its wage gains in parallel; the results are bit for bit the same (CI pack, all tables identical). The segment check had taken the CI pack's calibration from 1,025 s to 1,847 s on 4 threads; it now takes 1,273 s (#1053). The PR workflow's small-pack job no longer runs `run_limits` (about 14 minutes): it runs nightly and locally, like gate item 6.
- An ensemble measures the block limits its members read at their distinct parameter sets at the same time before the members run, where each member measured its own in turn; a block's gain scale held by its segment steps is not measured again at that scale, and an edge search below an unstable step does not measure that step again (#1055). Gate item 6 on the CI pack: 3,631 s to 3,243 s on 4 threads (420cbc0, 2026-12-07), its outcomes bit for bit the same; 12,478 s of CPU, so the measurement itself is the cost.
- Packs calibrated at format 12 are refused: recalibrate (the full pack owner-side). `tests/golden/p2-fixture/calibration` is re-blessed at format 13.
- Elasticities without a block map (built by hand) keep their limits as given; `block_tick.rs` drops the map to set its own.

### Changed: the tariff comparison's reference is solved at the drifted fundamentals of the tick read (RFC 0437, ADRs 0594, 0595, #1038)

- `comparison::solve_pair` takes each country's initial-drift multipliers [A, L0] at the tick read (`systems::drift_factors`) and solves both reference equilibria there; `ceteris_reference::path::at_drift` applies them to the reference inputs (A and L0 of each enterprise, the value of non-employment at the A multiplier). `p3_reference_ci` solves one pair per read tick (48 and 144), and `ceteris explain --reference` solves at the run's last tick. The nesting check is unchanged (its harness runs drift off).
- On the CI pack the mean wage now agrees at month 144 (1.008 of the reference effect) and China manufacturing output is flagged (2.007; 0.958 without the prior draws, #1041). Results in `tests/perf/p3-gate.md`.

### Changed: the money-anchored origin gain's block cap comes from that rule's own block map (RFC 0436, ADRs 0591 to 0593, #1017)

- Calibration format 12 adds the anchored block limit of a_o for each cell, default mode and frictionless (`anchored_block_limit_*` in `econ_calib_cells.arrow`), measured on the anchored rule's block map (ADR 0575's step at kappa2 0) with the gain scale on a_o alone. Under the anchor a run caps a_o at the share P03d of it in place of the stock-flow block limit, and the anchored stock limit is measured at that cap. The stock-flow rule is unchanged; the anchor is off by default.
- Packs calibrated at format 11 are refused: recalibrate (the full pack owner-side).
- `tests/golden/p2-fixture/calibration` is re-blessed at format 12: the two columns are added; the p2 goldens do not move.

### Added: the short-run trade elasticity measured in the model, and rho fitted to it (RFC 0435, ADRs 0586 to 0590, #200)

- `ceteris_calibrate::short_run` runs Boehm, Levchenko and Pandalai-Nayar's (2023) local projection on the model's own flows: a fixed draw moves every tariff between countries with provinces by up to P199 at month 24, CRN-paired members give the log change of each pair's annual ex-tariff value for h = 0 to 10, and OLS with importer-good and exporter-good effects gives the elasticity at each horizon. `fit` bisects on the half-life of P53 for the one-year over ten-year ratio P198 = 0.76 / 2.12.
- `short_run_ci` runs the fit on a calibrated pack, report-only, and prints the path beside BLP-N's and 15.7's free moment at the fitted rate (`SHORT_RUN_K` members per arm, 8 by default). P53 and S12 stay as they are until the full pack's run (ADR 0590).
- Tariff edits due at one tick now share one kernel rebuild; the world ends as when they are applied one by one (tested), and 50 edits on the CI pack take 0.09 s, was 3.7 s.

### Added: the tariff experiment against the reference equilibrium (RFC 0434, ADRs 0581 to 0585, #1020)

- `ceteris_calibrate::comparison` computes the J2 outcomes over the world price index in both models (US and China manufacturing output, the China to US manufactured flow, the US manufactured price, the mean wage), solves the reference's two equilibria at the calibrated pack's own point (`solve_pair`), and grades them: the frictionless nesting check (10%, P196) and the frictions-on agreement test that raises the 14.7 flag (interval, or sign and 12.5%, P197). `export_pack`'s trade parameters are now `pack_trade`.
- `p3_reference_ci` runs both on a calibrated pack (`P3_GATE_K` members per arm, 8 by default), in `scripts/pack-ci.sh` outside the PR workflow. On the CI pack the nesting check passes (largest miss 0.12%) and at month 144 four outcomes agree and the mean wage is flagged (0.62 of the reference effect); attribution is #1030. Results in `tests/perf/p3-gate.md`.

### Changed: P3 gate tests run on the full pack (#171)

- `p3_gate_ci` takes the members per arm from `P3_GATE_K` (default 8; 32 on the full pack, J2).
- The year-relabel test accepts the full pack's second manifest year (its build config's).
- Full-pack gate results at main 518f34a recorded in `tests/perf/p3-gate.md` and `tests/perf/flatness.md`.

### Added: the stock term's block limit for both price rules (RFC 0432, ADRs 0573 to 0575, #908)

- Calibration format 11 adds the block stock limit K_b for each cell, for the stock-flow and the money-anchored rule, default mode and frictionless (`stock_limit_*`, `anchored_stock_limit_*` in `econ_calib_cells.arrow`). A run caps each market's inventory gain at min(kappa2, m L2_cell, m K_b); the money-anchored rule's stock term now reads that per-market gain at the cell's capped origin gain instead of one uniform kappa2. Older calibrations are refused: recalibrate. kappa2 is 0 by default (ADR 0508), so runs and goldens at the defaults are unchanged.
- On the CI pack the Chinese fuel block mode is gone with kappa2 on: the radius at kappa2 0.05 and 0.1 reads 1.0005 and 0.9994 (stock-flow, was 1.160 at 0.1) and 1.0001 and 0.9990 (E3, was 1.0146 at 0.05), each within its resolution of 1.
- `tests/golden/p2-fixture/calibration` is re-blessed at format 11: every column is as before (pack compare) and the four stock-limit columns are added; the p2 goldens do not move.

### Changed: the stability radius over 600 ticks, with its resolution (RFC 0431, ADR 0572, #1013)

- `stability_radius_of_the_switch_set` measures the radius over at most 600 ticks and prints its resolution, the standard error of the mean log growth of the 40-tick windows of the second half, on the `stability radius:` line (`resolution x/ 1.0008`). The per-tick growth line is replaced by 40-tick window means. Ablations and the tick-length check stay at 120 ticks. On the CI pack E3 reads 1.0004 x/ 1.0008 and off 0.9996 x/ 1.0009; the 120-tick window could not tell 0.998 from 1.002 (#1012).

### Changed: border x10 reported in its own test, skipped on the CI pack (#1009)

- `scripts/pack-ci.sh` skips `openness_within_1_5_of_icio`, which has failed on the CI pack since the job's first runs (class group [2] at 0.44 of ICIO). The CI pack's rest of the world has no provinces or gateways (RFC 0353, ADR 0370), so it cannot export, while the ICIO targets count imports from every partner: the border fit clamps goods 2 and 1 at nu 0, and with the epsilon fit on, good 2 misses its target for every theta in (6.2, 20.9). The criterion (ADR 0207 criterion 1) stays asserted on the full pack, where it passes; `benchmark_cases_are_reported` still prints the CI pack's openness per class.

- `scripts/pack-ci.sh` also skips `x10_overflow_diagnosis` (#971), a full-pack diagnosis that indexes province 3901 and enterprise 35741 and so panics on the CI pack's 1,340 provinces.

- The x10 case of `benchmark_cases_are_reported` moves to `border_x10_is_reported` (report only, RFC 0090), printing the same `border x10:` line. `scripts/pack-ci.sh` skips it: on the CI pack x10 ends in #975's ledger overflow, and since the wage floor (#995, #998) at tick 1044 instead of 473, past the small-pack timeout on a hosted runner. Full-pack runs still report it.

### Added: the rational-expectations storage switch from a run (RFC 0419 D7, ADR 0541, #962)

- `ceteris calibrate --pack DIR --re-storage` (and `export --pack DIR --re-storage`) export and calibrate under the approved storage values and the switch, sigma_g (P189) from the pack's `econ_supply_shocks` and g_n (P190). The export's `params.json` adds `re_storage_sigma` and `re_storage_normal_gain` under the switch only, so exports without it are unchanged; the calibration's block limits are computed under the switch, and the structural digest now encodes it.
- `ceteris run --switch re_storage` (`section.re_storage`) runs a pack calibrated under the switch; a run refuses the switch on a pack calibrated without it, and a pack calibrated under it without the switch. `scripts/pack-ci-re.sh` calibrates the CI pack under the switch and runs its switch-on test (border x2: the stored goods' stocks 1.127 of base at tick 36, 0.973 with the switch off). Runs, goldens and digests without the switch are unchanged.

### BEHAVIOUR: E3 without the credit line on traded input orders (RFC 0430, ADR 0571, #999)

- Under `PriceAnchor::e3` an enterprise's traded input orders are no longer scaled down to its cash plus one loss cap (ADR 0344's line, withdrawn); pay on sales and the chained anchor index stay. On the 2000 pack at border x1.1 the line stopped import-dependent provinces for good (Malta first: output swung period 2 and stopped at 0 by tick 53), their cells then climbed without bound, and the run overflowed the ledger; before the wage floors it gave EU27 welfare -2317.6% and a G3 correlation of -0.653 (#942). Without it x1.1 settles: G3 0 wrong of 80, median 1.161, correlation 0.985; EU27 -2.151%, JPN -0.486%. The fixture's x10 ensemble keeps 31 of 32, as on main. Runs with the anchor off or E1 are unchanged bit for bit.
- `base_scorability_is_reported_per_price_rule` asserts a stationary base under E3 too: the E3 base on the 2000 pack settles (7.4e-8).

### BEHAVIOUR: the wage floor with frictions on (RFC 0429, ADRs 0569, 0570, #997)

- With frictions on, the new wage is the larger of ADR 0019's step and the floor z w0 P / P0 that #996 gave the frictionless wage, applied after the wage clip and the downward rigidity; a rise to the floor is not clipped. Where it binds the province takes unemployment above u*. On the fixture with one province's A cut to a fifth the frictions-on run now reaches the reference's floor root (1.3e-5 at 1,200 ticks; 1.56 without the floor). Every floor is slack at the data state, so runs where none binds are unchanged.
- Golden move: `tests/golden/p3-workbench.txt`, the four `tariff` members. Their edit sets country 0's wages to 1.1, about 2% of the floor, which now lifts them in the next tick; the `main` members and the P0 and P2 goldens are unchanged.

### Fixed: a tracked tally past i64 panics instead of wrapping (#911)

- `Ledger::tally` (the per-tick net of the tracked flows: wages, dividends, rebates) was summed with plain `+=` in `i64`, so in release a tally past `i64` wrapped silently while a balance past its range panicked. Every tally update is now checked and panics with "tally overflow"; where values fit, every bit is as before. Found by the Kani harness `tally_out_of_range_panics`.
- Kani bounded model checks of the money identities in `ceteris-core`'s ledger (`#[cfg(kani)]`, run by `scripts/kani.sh`): `moved` is exact within the account kind's range and panics outside it; transfers among narrow and wide accounts keep the balances summing to zero, each balance at its credits less debits, and the tally at the tracked net; the tally is exact where it fits `i64` and panics where it does not. Each harness fails on a planted violation.

### Changed: the CI pack regenerated at main, with the supply-shock table (#962, #978)

- `tests/fixtures/pack-ci` cut again by `ceteris pack subset` from the 2000 pack's econ tables rebuilt at main: it now carries `econ_supply_shocks.arrow` (sigma_g of P189, which the RE storage switch reads), and its econ tables follow the pack build as it stands (`econ_countries` region and `price_level_basis`, `econ_goods` thetas, `econ_provinces` sector value added, the rest-of-world centroid). `tests/golden/pack-ci.txt` reblessed; `p2-pack.txt` moves on `econ_supply_shocks.arrow` only.
- `pack subset` keeps nulls in text columns (`price_level_basis` is null for a non-PWT economy) and still refuses them elsewhere; `price_level_basis` takes the `first` rule.
- P189 and the RE storage study record the RFC 0424 values: sigma 0.1074, 0.0938, 0.1621, 0.3452 a tick for goods 0, 1, 2, 5; Gouel and Legrand's measure on good 0's series 0.0217 against their 0.021.

### Decided: which Human Mortality Database series the pack reads (RFC 0425, ADRs 0559 to 0561, #502)

- Life tables by sex, population on 1 January and births join `lt_both.zip` as held-out P4 checks of the sex gap, the age-sex structure and births; the other by-statistic and cohort files are not read; STMF weekly deaths waits for 1.x and HCD causes of death for the release that builds causes. HMD stays validation only, fetched and pinned, never bundled in a pack or a release, which may carry derived checks with HMD's citation. `sources.toml` and the spec 16 dataset table record it; the readers come with the owner's download (follow-up issues).

### Changed: agriculture's supply shock in calories, about a line in levels, from 1961 (RFC 0424, ADRs 0556 to 0558, #978)

- `econ_supply_shocks.arrow`: each good's sd is now of ln(x / line), the line the least-squares line of world production in levels (Gouel and Legrand's trend), from the source's first year (1961 at the earliest) to 1999; goods 0 and 5 start in 1961, goods 1 and 2 in 1980, and each row records its own window. Good 0 is FAOSTAT world wheat, rice paddy, maize and soybeans in kcal (FAO handbook factors), in place of cereals in tonnes. The table's columns are unchanged; its values and the P2 pack golden's hash move at the next owner-side build.
- The build report adds each good's first-difference sd over sqrt(2) and Gouel and Legrand's own measure on good 0's series over 1961 to 2006, printed against their 0.021. The first build's 0.0325 was 1.55 times it, mostly the line in logs leaving crop output's concave growth in the residuals.

### BEHAVIOUR: labour capped by the same-tick local chain (RFC 0423, #942)

- At E1 each province's local chain is run on the output its labour targets give; an enterprise whose chain output is cut hires only the labour that output needs (ADR 0553). ADR 0266 capped labour on traded inputs only, so a firm short of a local input kept hiring on its notional target: under border x10 on the 2000 pack a firm with no output paid a wage bill past the ledger at tick 68 (#971). Where the chain cuts nothing, every bit is as before.
- Frictionless mode: the wage clears on the chained targets, and where the chain leaves no enterprise able to hire, the last wage is kept rather than halved (ADR 0554).
- The fixture's E3 x10 ensemble meets the go number and the gate numbers in 32 of 32 members (was 0 and 0); `e3_x10_ensemble_record` bands re-fixed at 27 to 32 (ADR 0555).

### Fixed: a group at its nu cap is judged at the settled class scales (RFC 0422, #972)

- The epsilon trial and the class fit returned a group's too-little-cost or infeasible error from their first border fit, at unit class scales, before a class with pinned groups got its s_c (ADR 0376). They now hold the group at its bracket end and return the error only if it still stands once the scales settle (ADR 0552, amends ADR 0387). A trial with no held group is bit-identical, so fit caches stay valid.
- Found by the solver stress sweep on the CI pack: with class 0 at true s_c 0, `fit_epsilon_at` failed at epsilon 0.8 and 1.5, and in the full search the error pushed the search toward a larger epsilon.

### Brexit cases asserted in band; RFC 0370 accepted (#560)

- Hard and soft Brexit are in their RFC 0350 bands at the 3 December flagship rescore (main 2e207994, #802): GBR welfare -1.617% (band [-4.0%, -1.33%]) and -0.846% ([-2.0%, -0.67%]), from -0.851% and -0.360% at 5dcc661. The move comes from scoring like for like with Dhingra et al. 2017: the integration term in the shock files (#713) measured against an integrating EU28 baseline (#944).
- RFC 0370 D1 to D3 accepted (ADRs 0549 to 0551). `eu_loses_from_soft_brexit` and `benchmark_cases_are_reported` now assert the bands, in place of the pins that failed when a case entered its band; the study records the outcome and that its "still miss" estimate was wrong.

### Added: supply-shock table of the stored goods (RFC 0421, #960)

- The econ build writes `econ_supply_shocks.arrow`: for goods 0, 1, 2 and 5, sigma_g (P189) = sqrt(12) times the sd of log world production about a linear trend, 1980 to 1999, with the series measured and its source (ADRs 0546 to 0548). Good 0 is FAOSTAT world cereals, goods 1 and 2 EIA world oil plus gas and coal in MTOE, good 5 six USGS DS140 base metals at 2000 unit values. `pack subset` copies the table.
- `fetch.toml`: the FAOSTAT crops and livestock file is required (it was optional); six DS140 workbooks are new manual entries, pinned at the first `pack fetch --record`. A pack build without them stops and names the file.

### BEHAVIOUR: one price clip of 0.3 for every good, wage clip P191 (RFC 0371, #723)

- The price step clip `c_max` (P03c) is 0.3 log points a month for every good; P151, the storable goods' separate 0.3, is retired, and the wage step clip is the new `c_max_wage` (P191, 0.1) (ADR 0543, amends ADR 0106). With 0.1 on non-storable goods, a local good made from storable imported inputs could not raise its price as fast as its input cost, so after the border x10 shock its value added stayed negative and output stayed at 0. Border x10 on the CI pack now runs 120 ticks without a ledger panic and ends at 0.9904 of base output at base prices (main: panic in step 60); `x10_restart` (switch-on test, ADR 0544) runs in `scripts/pack-ci.sh`.
- Snapshots and the calibration digest keep their bytes: the wage clip sits in the slot `c_max` held and the price clip in `c_max_storable`'s, so calibrated packs, the CI pack and the fit cache stay valid; a snapshot written before this change reads its storable clip as every good's price clip. The parameter export names `c_max_wage` P191.
- Fixture goldens move where a non-storable cell's gap passes 0.1: `p2-econ.txt` from tick 12 (the island's local cells clip at tick 2 on the fixture), `p3-workbench.txt` at tick 24, and the fixture export's `params.json`; the reference solution does not move (a steady state, no clip binds).
- Tests: every good clips at `c_max` (`every_good_clips_at_c_max`); `cycle_fixture_prices_stay_bounded` and `x10_restart` un-ignored. The dual tangent check picks a market cell at a smooth point, since under 0.3 the first traded cell sits at a stockout kink at tick 24. The fiscal fixture checks each country's personal income, VAT and corporate bases over the run, not at tick 14 alone: the island's corporate base is its pool, which its market's stock building keeps negative from tick 2 until tick 13 on main and past tick 14 under 0.3.
- The E3-alone x10 ensemble's C1 count falls from 10 to 0 of 32 (every member freezes, index 15.1 to 16.5, output 0; with 0.1 for every good it stays 10); its band is re-fixed at 0 to 5 by RFC 0420 (ADR 0545). E3 is off by default and its x10 verdict was "not met" before.
- Merge waits on the full 2000 pack's counterfactual and RFC 0350 band rescore (ADR 0544).

### Flagship runs copy a symlinked pack and record a kill (#893)

- `scripts/flagship.sh` resolves the source pack with `pwd -P`. With `data/packs/2000` a symlink to another checkout's pack, `cp -R` copied the link, so the econ step and the calibrate copy wrote into that pack and the logged source hash was the hash of empty input. The script now also stops if the run's pack is a symlink.
- A run stopped with SIGTERM or SIGINT records exit 143 or 130. It recorded 0, so a killed run read as finished and `notify.sh` reported "flagship ok".

### Calibrate reads packs built by the pipeline again (#891)

- The epsilon fit took each traded good's tariff group from an `econ_goods` column that the econ build never writes, so `ceteris calibrate --pack` failed on every built pack after #714. It now uses the goods the economy reads, which supplies the P2 groups.

### Source archive of chosen sources, with credits (#889)

- `ceteris pack archive-stage DIR --source ID` stages only the named redistributable sources, so the World Bank and EIA files, which their publishers replace in place, can be mirrored ahead of a release. Every stage writes `NOTICE.txt` with the licence and attribution of each staged source.
- `scripts/publish_pack_zenodo.sh` runs on macOS, and the record states CC BY 4.0 with each file keeping its source licence.

### WDI and EIA international files re-pinned (#887)

- Twelve WDI indicator zips (sector shares, GDP, resource rents, current account, exchange rate, tariffs) and EIA `INTL.zip` in `fetch.toml` are pinned to the current upstream files. With #869 and #885 every WDI pin now matches the World Bank's republication of 2026-11-11. Year-2000 values were not compared with the old files; a pack built from them can differ from one built before.

### WDI PPP and WID validation files re-pinned (#885)

- `wdi_NY.GDP.MKTP.PP.CD.zip` and `wid_all_data.zip` in `validation.toml` are pinned to the current upstream files (95240 and 819884358 bytes; WID is 67 MB smaller than the old pin). Only the full-pack `econ_build` tests read them; no pack table changes.

### Quantiles, masks and observable tables in workbench/v1 (#751)

- `ceteris ensemble` and `effects` write `quantiles.arrow` (each branch's 5th, 50th and 95th percentiles across members per outcome); `effects` also writes `masks.arrow` (the per-province wage difference with its sign share; the masking threshold stays a view setting). The six observable tables of ADR 0087 are declared in the schema with no writer.

### Crash path: panic hook, app log and fuller repro bundle (#578)

- The app logs with `tracing` to `ceteris.log` in its log folder (`~/Library/Logs/Ceteris` on macOS, `$XDG_STATE_HOME/ceteris` or `~/.local/state/ceteris` elsewhere), rotated to `ceteris.log.1` past 4 MiB, `info` by default and `debug` with `CETERIS_LOG=debug`; library `log` records go there too. Halts and panics are logged, run contents are not (ADR 0214).
- A process-wide panic hook logs every panic; one on any thread but the sim's writes a repro bundle and prints its folder and the prefilled issue URL, so a UI or GPU thread panic is no longer lost. Sim-thread panics stay halts the window shows.
- Every bundle now adds `build` (engine id), `pack-hash` (SHA-256 of the pack's `manifest.json`), the scenario file named by `CETERIS_SCENARIO` as `scenario.toml`, and `log-tail.txt` (last 200 lines). `ceteris replay` ignores the new keys, so bundles stay version 1.

### Good-level tariffs for the direct theta per class (#806)

- `ceteris gravity` fits theta per class by one pooled PPML with directed-pair effects on good-level applied tariffs from MAcMap-HS6 2001 when the cache holds `macmap-hs6-2001.csv`; without it the two-group tariffs read the agreement effect as theta (#241), so a stop rule fires and nothing is written (RFC 0405, ADRs 0503 to 0505). The tariffs are non-commercial and stay out of the pack; the estimate is a research one, fetched and run owner-side.
- Sources: CEPII MAcMap-HS6 registered (fetch only, closed-source-only).

### WDI files re-pinned (#869)

- `wdi_SI.POV.GINI.zip`, `wdi_SP.POP.TOTL.zip` and `wdi_SP.POP.1564.TO.ZS.zip` are pinned to the World Bank's republication of 2026-11-11 (4 to 6 bytes larger). Year-2000 population and working-age shares of GBR, USA, CHN, DEU and JPN equal the values in the CI pack built from the old files; those countries take their Gini from SWIID.

### A download runs outside a checkout; macOS app bundle; flat source archive (#802)

- A downloaded build reads the pack configuration shipped with it and keeps its cache and the packs it builds in the per-user data folder (`~/Library/Application Support/Ceteris`, `~/.local/share/ceteris`), so `ceteris setup` and the app's first-run screen work outside the repository; the app opens a fuller pack once built, else the shipped prebuilt pack (RFC 0404, ADR 0500).
- `scripts/package_app.sh` stages `Ceteris.app` on macOS (app and CLI in `Contents/MacOS`, configuration, prebuilt pack, icon and notices in `Contents/Resources`; ADR 0501). The macOS Steam depot now maps subdirectories.
- `ceteris pack archive-stage` writes flat names (`dir/file` becomes `dir__file`) and refuses colliding names; `scripts/publish_pack_zenodo.sh` refuses a directory with subdirectories (ADR 0502).

### Branch snapshots follow the retention tiers and thin before tiers change (#838, part)

- The workbench takes each branch's snapshots on the ADR 0212 grid (every 12 ticks for 25 years, then every 60). Over a disk budget it proposes the smallest widening of the other branches' snapshot intervals that fits and the bytes it frees, and applies it on the user's yes, leaving the live branch and every state hash unchanged. A chunk deleted from the store makes the branch replay from an earlier snapshot instead of failing. The app's prompt follows the cache budget (#796).

### Flagship sources checked before the run (#868)

- `scripts/flagship.sh` runs `ceteris pack fetch` in the terminal before it detaches, so a source that no longer matches its pin or a missing manual download stops the command at once instead of voiding the run after the downloads.

### Export notices and table lineage (#828)

- `manifest.json` records each table's `lineage`, the sources it derives from, by build stage (RFC 0403, ADR 0497); `pack subset` keeps it less the excluded sources. It is not in the pack hash.
- `ceteris export`, `run`, `run FILE`, `ensemble`, `effects` and `explain` write `NOTICE.txt` beside their output when they read a pack: the credits of every source in the pack's lineage, and the sources that bar redistribution, whose derived initial state and input tables stay for local use (ADRs 0498, 0499). A pack built before this is credited by its manifest's sources.

### Running a scenario pins it to this build (#818)

- `ceteris run`, `fetch`, `ensemble`, `effects`, `explain` and `bisect` refuse a scenario file whose engine or pack differs from the running build, naming both and pointing to `ceteris resimulate` (ADR 0440). Templates (`UNPINNED`) still run on any build. The fixture world pins as pack `fixture`; `resimulate` gains `--fixture`. `serve` stays read-only and reads files from any build.

### Entry-exit and survey-expectation sources (#811)

- Spec and sources: Census Business Dynamics Statistics, Eurostat business demography and OECD SDBS business demography are registered for firm entry and exit rates, the moment of P52 once the entry-exit kernel is wired. Survey inflation expectations become a held-out test on the 2011 to 2018 survey check, the gain being fitted to 2000 to 2010 only (RFC 0402, ADRs 0495 and 0496).

### Numbers and dates through ICU4X (#844 item 4)

- Inspector values, legend numbers, byte sizes, percentages and the clock's date are formatted by ICU4X (`icu_decimal`, `icu_datetime`, compiled CLDR data) in the locale's rules through `ceteris_app::formats` (ADR 0220). The shipped `en` formats as CLDR international English (`en-001`), so dates keep the day first ("15 Mar 2000").
- Compact numbers follow CLDR's short form with three significant figures: thousands read "1.23K" (was "1.23k"), and values under ten drop trailing zeros ("-0.5", was "-0.50"). Unit words (B, kB, MB, GB, %, n/a) moved to `rust.ftl`.

### Pseudo-locale render covers Rust-side text (#844 item 2)

- The every-panel test (#793) now fills the panels with text formatted from `rust.ftl` in the locale under test (status, legend, inspector, Why panel, errors, halt title, Credits and pedia lines) and paints the setup window through the app's own code, so the pseudo-locale's longer strings are checked for clipping at 100% and 200%. The setup window's painting moves into one function the app and the test share.

### Rust-side app text through the strings model (#844 item 1)

- Text the app builds in Rust (status lines, errors, dialogs, legends, map-mode notes, inspector rows, the Why panel, setup rows, the Credits note) comes from `app/locales/en/rust.ftl` through `ceteris_app::strings::tr`, so the pseudo-locale reaches it and a translation can replace it (ADR 0220). Worker threads format in the same locale.
- `app/tests/strings.rs` fails on English text in a Rust literal outside the modules it names (diagnostics shown inside a localized message, the command language, key chords, OS setting keys, profiler labels, month names), on an unused message and on a `tr` id with no message. Dates and compact numbers wait for ICU4X (#844 item 4).

### Neural posterior estimation (#764)

- `ceteris_calibrate::inference::npe` trains a mixture density network on simulations from the prior and draws posterior samples for any observed summaries (RFC 0400, ADRs 0492 and 0493). It runs on the in-tree network of ADR 0427 (`inference::nn`: tanh layers, Adam and the mixture head, each gradient checked against central differences). Calibration-side only; nothing in a run changes.
- On a linear Gaussian toy it recovers the known posterior (means within a quarter of a posterior sd, sds within 10 percent, the correlation within 0.04) and passes simulation-based calibration; trained networks reproduce bit for bit across runs and thread counts.
- `npe::Config::noise` trains on simulated summaries plus the Kennedy-O'Hagan discrepancy, an error of sd `Target::scale` per summary (RFC 0401, ADR 0494), so NPE uses the same observation and model-discrepancy variances as ABC and history matching. On the toy with an unmodelled error, NPE without it fails simulation-based calibration and NPE with it passes.

### User and developer guides (#791)

- RFC 0394 (ADRs 0476 to 0478): `docs/book/` is an mdBook with a user guide (install and first run, a first fork, comparing branches, exporting, the command line), methods pointers and a developer guide (building and testing, the pack, determinism rules, decisions, a style note for user-facing text); `mdbook build docs/book` writes it to `target/book`. `ceteris-rows check` now fails on a missing or unlisted page or a broken link in the book. `scripts/check_missing_docs.sh` holds each library crate's undocumented public items to `scripts/missing-docs.toml` (2,000 in all today), so the count only falls; `ceteris-fuzz` and `ceteris-geos-coverage` are fully documented and now warn on a missing doc comment.

### Free parameters of 1.0 within the cap (#805)

- Spec: merchant inventory coverage (P02) is measured from US merchant wholesale inventories over sales and EIA stocks, and the sovereign spread function (P21) is estimated outside the simulation from default onsets and euro-area spreads. 1.0 counts 55 free parameters against the cap of 60 (RFC 0399, ADRs 0489 to 0491). The estimates land owner-side; the coverage values move the goldens after the kernel freeze.
- Sources: Census Monthly Wholesale Trade Survey and the Bank of Canada and Bank of England Sovereign Default Database registered.

### Inflation expectations per currency area (#778)

- Spec: expected inflation becomes one per currency area, with its gain set by the area's de facto regime class: floats fitted to the Philadelphia Fed and ECB Surveys of Professional Forecasters (2000 to 2010), pegs following their anchor, freely falling areas a Cagan (1956) gain. A Coibion-Gorodnichenko survey check on 2011 to 2018 is registered, and heuristic switching stays out of 1.0 unless an ablation shows a gain (RFC 0398, ADRs 0484 to 0488). Built with P5a after the kernel freeze.
- Sources: Philadelphia Fed SPF (closed-source-only: no reuse licence stated), ECB SPF and BLS CPI-U registered for the gain fit.

### Disputed areas on the map (#797)

- The pack gains `web/disputed.fill` and `web/disputed.json` from Natural Earth's admin-0 disputed-areas layer 5.1.2 (public domain), joined to `crates/ceteris-pack/config/disputed_2000.toml`, which gives each of 94 areas its holder and claimants on 1 January 2000 and leaves out five features whose dispute began later (Crimea, the Donetsk and Luhansk areas, Abyei after 2005, and Natural Earth's Israel point-of-view feature). A Natural Earth feature missing from the table fails the build. Owners rebuild the pack to get the layer; without it the app runs as before.
- The political mode dashes each disputed area's edge and hatches its inside; every mode picks it, and the inspector names the holder in 2000 and every claimant, with the source (ADR 0222).
- The pedia has a page per disputed area: holder, claimants, the 2000 situation, the source and the rule the model follows (ADR 0006, ADR 0222).

### High contrast, reduced motion and reduced transparency (#793)

- View has High Contrast, Reduce Motion and Reduce Transparency. Each follows the OS at start (macOS universal access, GNOME) and a value set in View is kept in the settings file (RFC 0397, ADRs 0480, 0481 and 0483).
- High contrast draws the chrome black on white with darkened accents and black rules: text at 7:1 or more, control edges at 3:1. Secondary text in the default theme is now drawn at one opacity that meets WCAG AA everywhere it appears; it was as low as 2.6:1.
- Reduced motion recolours the map at each tick without easing between ticks; reduced transparency makes rules and hover fills opaque.
- A test opens every panel at 100% and 200% and fails on clipped text or an unlabelled control. It found the About panel cutting off its version line at 200%: About and Credits now scale with the UI and scroll, and the map has an accessible label.

### Strings model, no-literal lint and pseudo-locale (#792)

- Every user-facing string in the Slint markup comes from `app/locales/en/app.ftl` through a `Strings` global that `build.rs` generates from the Fluent file: a message is a property, or a function of its variables (ADR 0220).
- `CETERIS_LOCALE=pseudo` shows the pseudo-locale: English accented and 30 percent longer, to find clipped or hard-coded text.
- `app/tests/strings.rs` fails on a string literal in Slint markup outside paths, command ids, pedia term keys and font names, on a message the markup never uses, and on a message a shipped locale cannot format. Rust-side text, the clipping render test and the locale setting are #844.

### Path signatures, prior predictive, regime scans (#764)

- `ceteris_calibrate::inference` gains the crate-free part of #764: depth-2 path signatures of standardised series with a time channel (Chevyrev and Kormilitzin 2016), Monte Carlo prior-predictive moments for setting the model-discrepancy variance, `Target::scale`, and a regime scan that labels runs stable, cyclical (Fisher's g test on the detrended periodogram, 2 to 12 year periods, 1 percent level) or crisis-prone (more than one episode per decade) and reports posterior mass within one design spacing of a regime boundary. Offline tools: no kernel, no run path, no golden moves. NPE, learned summaries, robust inference and surrogates stay open on #764.

### `ceteris run` for one member (#201)

- `ceteris run FILE --branch B --seed S --ticks N --fixture|--pack DIR --out DIR` runs one member of a branch (the seed's position in the scenario's seeds), writes its `outcomes.arrow` and prints the run hash and state hash; its state matches `fetch` for the same branch and seed. Every verb of the P3 plan's F1 list is now built. An end-to-end test (new, fork, edit, ensemble, effects on the fixture) checks the tables and run hash are reproducible. ADRs 0113 and 0197 record the Arrow-IPC-only decision. No golden moves.

### About, Credits and release notices (#790)

- About shows the engine version and code licence beside AboutSlint, and links a Credits screen that lists every data source of the open pack (or of every source that can feed a pack) with its licence and attribution, generated from `sources.toml` (ADR 0217).
- `ceteris pack credits [--pack DIR]` prints the same list; a pack source missing from the register is an error.
- `tools/notices` writes `THIRD-PARTY-NOTICES.txt` from `cargo metadata`: every crate the shipped binaries link, its licence expression, its licence files once each, and the standard text for crates that ship none. `scripts/package_app.sh` stages it with `DATA-CREDITS.txt`, `LICENSE`, `NOTICE` and the font licences.

### Why panel in the app (#204 W4)

- Under a province's fan charts, "Explain this difference" splits the branch's effect on the map variable at the cursor over the channels that can be shut (prices, wages, trade shares) and the direct part, by Shapley value per member under CRN, as in `ceteris explain` (ADR 0049). The panel ranks the parts as shares of the mean effect with 90% bootstrap intervals over members and signed bars, greying a part whose interval crosses zero. It runs on its own thread; both background jobs share one load of the economy.

### Fan charts in the app (#204 W3)

- With the difference map on, picking a province shows its fan chart: the branch (violet) and its parent (ink) as the median and the 5th to 95th percentile of the members, sampled about 48 times from tick 0 to the cursor, and beside it the paired difference with its mean and band against zero. Titles state the finding, subtitles the units, the source line the branches and member count; series are labelled directly (ADR 0137). `ceteris_econ::ensemble::run_pair_path` reads a member's outcome along the way; the hashes are those of `run_pair`.

### Stability radius in the flagship report (#776)

- `scripts/flagship.sh` measures the tick map's stability radius at the calibrated state for the run's price rule and `flagship_score.sh` reports it, with a tick-length check, under "Reported, not scored" (RFC 0393, ADRs 0471, 0472). `cargo test --release -p ceteris-calibrate --test stability_radius -- --ignored --nocapture` prints the full decomposition: growth per tick, mode by good and country, each term's share and ablation radius.

### Supply-chain checks and parser fuzzing (#794)

- `deny.toml` gains RustSec advisories (vulnerabilities and yanked versions fail; unmaintained and unsound fail for direct dependencies), bans (wildcard requirements fail, duplicates warn) and sources (crates.io only). `scripts/check_deny.sh` runs it on the root, app/ and fuzz/ workspaces. What it found is fixed: calamine 0.37 to 0.39 (RUSTSEC-2026-0436, CFB parser panic and OOM), url 2.5.9, rustix 1.1.6, and in app/ pulldown-cmark 0.13.6 and a yanked async-executor; Slint's royalty-free licence gets the exception ADR 0217 asked for, BSL-1.0 is allowed, and every crate is `publish = false`, so internal path dependencies are not wildcards.
- New crate `ceteris-fuzz`: harnesses for the scenario parser, a scenario's interventions applied to the fixture world, the replay tape and the store manifest, run on stable by `cargo test` over the shipped scenarios, their truncations and byte flips, and random input. `fuzz/` drives the same harnesses with libFuzzer (`RUSTC_BOOTSTRAP=1 cargo fuzz run <target>`).

### Ensemble spread: business-cycle generators and initial-data draws, by design (#779)

- RFC 0391 (ADRs 0463 to 0466): the default run will draw two monthly AR(1) processes per country, productivity and real government consumption, estimated on 2000-2010 PWT and WDI data and never tuned to model output, keyed for common random numbers, and initial data where sources disagree or a table is imputed. The one-day spike's go/no-go is registered in PREREGISTRATION.md section 4 before it runs: coverage in the section 4 band, kappa1 paired-effect interval at most 1.5 times its priors-only width, bit-identical hashes. Design and registration only; the build waits for a spike go and the kernel freeze (#629).

### Real-time vintages, the sealed window and Monte Carlo error in the scorer (#739, #785)

- RFC 0390 (ADRs 0460 to 0462): forecasts are scored against the first release, with the latest-release score beside it; a run from an origin reads only releases dated by its 1 January, and so does the WEO benchmark; origin packs take headline aggregates from the real-time vintage where an open source holds it (pack side in #226). `ceteris_score::vintage` reads a series' releases from CSV and serves `as_of` and `outcome`; `ceteris_score::sealed` refuses 2019 to 2024 without the sealed-gate flag, which is made only by opening the gate and writing a changelog entry; `metrics` gains the ADR 0107 Monte Carlo errors (binomial and batch means over 8 batches). Library only: no kernel, no run path, no golden moves. The vintage files are fetched owner-side.

### ADB MRIO held-out IO cross-check (#500)

- `sources.toml` registers ADB MRIO (CC BY 3.0 IGO) as `use = "validation"`, class R: its 2000 table builds on WIOD national tables, which share supply-use tables with ICIO, so it is a cross-check, never an independent pass. `ceteris-score` reads a WIOD-layout MRIO onto the 10 goods (`mrio`), and `t0::io_check` scores the foreign share of traded-goods use (ratio check) and input coefficients (Spearman) against the pack's ICIO forms. `ceteris_pack::read::xlsx::each_row` streams a sheet whose labels are not one header row. `adb_mrio_never_calibrates` holds it out of the pack and calibration. The file is fetched and pinned owner-side; no golden moves.

### Settings file in the app (#789)

- The app keeps its UI scale and the last scenario in `settings.toml` in the platform's config folder, read at start and written on each change (RFC 0389, ADRs 0457, 0458). Keys a later build adds are kept, and a bad value is named. At start the app opens `CETERIS_SCENARIO`, else unsaved work a crash left, else the last scenario, else a new one (ADR 0459).

### Save, open and autosave in the app (#787)

- The app has a File menu: New, Open, Save, Save As (Ctrl+N, Ctrl+O, Ctrl+S), over the platform's file dialogs; the scenario file is the save (RFC 0388, ADRs 0452, 0453). The title stars unsaved work, and New, Open and closing the window ask to save it. Unsaved changes are autosaved into three slots in the platform's local data folder and reopened after a crash at the branch and cursor they were left at (ADRs 0454, 0455). A scenario from another build opens read-only, and File, Re-simulate on This Build writes a copy pinned to this build as a new file (ADR 0456).

### Difference map in the app (#204 W2)

- On a branch with a parent, a Difference toggle beside the economy modes shows any moving mode (price, output, net exports, wage, unemployment) as branch minus parent per province at the branch cursor: both branches run over the scenario's seeds with each member's register-prior draw shared (the runs of `ceteris effects`), on a thread of their own, newest request only. Diverging ramp of `diffmap`; a province whose members disagree on the sign is striped in ink. Picking a province adds the mean difference, its 90% bootstrap interval and the share of members agreeing on the sign.

### Free-parameter count (#786)

- Spec 17.1 is complete (P53 to P142, P143, P147, P152, P158 added) and each row has a kind, a dof and a scope (RFC 0387, ADR 0447). `ceteris-rows check` fails on a P code with no row, a stale count line or a 1.0 count above its ceiling; `ceteris-rows count` prints totals by scope and module. 1.0 counts 72 free dof against the cap of 60; #805 brings it down by the P9 gate.

### Scenario format version and opening across builds (#788)

- Scenario files start with `format = 1` (RFC 0383, ADR 0437). A file without it, with a later format or with an unknown field is refused with the reason named (ADR 0438); add `format = 1` as the first line of a scenario written before this change. One golden file per released format, with its run hashes, is kept in `tests/fixtures/scenario-format/`. The pack has a hash (ADR 0439). A scenario made with another engine or pack no longer runs on this build: the app names both builds, and `ceteris resimulate FILE --pack DIR --out NEW` writes a copy pinned to this build (ADR 0440). Run hashes and goldens are unchanged.

### Natural-experiment table for 1.0 (#781)

- RFC 0385 (ADRs 0441 to 0443): spec 15.5 tests the China shock at US-state level, the 2018 tariffs in aggregate and the 2022 energy shock in 1.0; 2008 and COVID move to 1.x with their channels named. PREREGISTRATION gains the tape rule for the sealed window and a section 7 row per episode, with benchmarks read in the source (page given). Builds: #814, #815; 1.x: #816.

### Leave-one-region-out runner and every country's region (#247)

- `ceteris_calibrate::inference::loro` runs the protocol of PREREGISTRATION.md section 5 (RFC 0381, ADR 0431): fit and score closures, stability within a factor 1.5 and the register range, transfer of passing moments, skill within 1.2 times the full-sample CRPS, each counted over exactly seven regions (six to pass), fewer reported as incomplete, every failure flagged. The pack now records the World Bank region of every country, ICIO economies included, and the CI subset's rest of world has none (ADR 0430). Offline tool: no kernel, no run path, no golden moves. Rebuild the pack to pick up the regions; the G3 results need the block calibrations and the full pack.

### Flagship rerun in one command (#770)

- `scripts/flagship.sh [PACK_DIR]` runs the flagship check of `reports/flagship-plan-2026-11-17.md` detached (caffeinate on the Mac): econ tables of a pack copy refreshed at the commit, refit and calibration, export, H2 and the benchmark under the default price rule, logs in `~/ceteris-logs/flagship/`. `scripts/flagship_score.sh` scores F1 to F3 and G1 to G3 against the pre-registered RFC 0350 bands (PASS, MISS or VOID). The benchmark's hard Brexit and US-China pins now assert after their numbers print, so x10 and USA welfare are reported whatever the verdict.
- A shock factor that would take a crossing below tau 1 stops it at 1 (RFC 0370 D3, #775): the Brexit integration term no longer panics the kernel; each shocked run prints the floored cells and the shortfall per floored cell.

### Held-out scorer crate (#246)

- New crate `ceteris-score`, the one library reader of validation sources: `Register::target` checks `use = "validation"`, the `validation.toml` entry and, for an H source, its `prereg.toml` entry; `open` checks the cached file's sha256. Metrics: fair ensemble CRPS, central interval, interval score, coverage, mid-rank PIT; T0 checks of RFC 0314 D3 (ratio band, Spearman, log RMSE); a markdown report where a miss is a row, report-only until P9. A test keeps every crate but the CLI from depending on it. Offline only; no run calls it, no golden moves.

### Synthetic-control SE by unit bootstrap (#763)

- The causal-validation runner's synthetic-control SE is the sd over 200 unit bootstraps (Arkhangelsky et al. 2021), replacing in-space placebos that overstated it for a mean treated series (0.179 against the bound 0.125; now 0.016, bound unchanged). A 5x pre-MSPE placebo screen kept no placebos and is recorded as a negative result. `validate_panel` takes a seed.

### Inference diagnostics: SBC, stacking, causal validation (#754)

- `ceteris_calibrate::inference` gains the ADR 0053 diagnostics (accepted by RFC 0375, `specs/inference/SPEC.md`): simulation-based calibration ranks with a chi-square uniformity test (Talts 2018), Bayesian stacking of held-out predictive densities with Bayesian-bootstrap standard errors (Yao 2018), and a causal-validation runner that scores difference in differences, synthetic control and shift-share against a known effect. Offline tools: no kernel, no run path, no golden moves. NPE, learned summaries, robust inference, surrogates and regime scans: #764.

### Inference toolkit: emulators, history matching, Sobol, ABC-SMC (#224)

- `ceteris_calibrate::inference` (spec 15.2, ADR 0113, `specs/inference/SPEC.md`): Gaussian-process emulators with fitted length scales, history matching by implausibility (cutoff 3), Sobol first and total indices (Saltelli 2010, Jansen 1999) and ABC-SMC with adaptive tolerances, all in Rust with Philox streams and fixed-slot reductions; every result has a SHA-256 digest that reproduces across runs and at 1 and 4 threads. Offline tools: no kernel, no run path, no golden moves. `examples/inference_toy.rs` runs the pipeline on the two-country toy world. NPE and the ADR 0053 diagnostics are not built.

### Per-class distance scale s_c fitted to each class's coefficient (#703)

- `ceteris calibrate` fits s_c (P179, ADR 0415) per theta class after the pooled epsilon root: s_c in [0, 4] and the class's border nu solved together to the class's PPML distance coefficient and ICIO shares; a class whose nu would fall below 0 keeps its share root and is reported as capped. The held-out data s.e. is clustered on the unordered pair (RFC 0369 D4, `ppml::fit_clustered`). Calibration only; no golden moves. The committed fit changes at the next refit.

### Pack build emits five theta classes (#669)

- `theta::model_classes` splits good 2 (coal and other mining) off the ADR 0023 rule's class with fuels (ADR 0408): `econ_goods` `theta_class` is [2, 4, 3, 0, 2, 0, 1] with good 2 at 13.53 and fuels at the joint 16.91. The rho panel's HS class labels follow, so `c3` is coal and `c4` fuels. The run takes theta from `TradeParams`; no golden moves. Rebuild the pack to pick it up.

### Border conversion through the financiers, off by default (RFC 0366 build step 3)

- With the currency layer on, international goods legs, the ADR 0310 foreign dividends and the ADR 0100 transfer cross currencies through the per-currency financier accounts (`Currencies::cross`, rounded half to even, rounding stays on the financier). The trade kernel is untouched: the econ side feeds it origin prices and spending in the numeraire and converts values back to each payer's currency. Per-currency conservation holds every tick (`bop_money_conserved_per_currency`); at unit rates the real allocation and every country account equal the run without the layer (`bop_at_unit_rates_matches_e3`). Layer off: no change, no golden moves.

### Currency layer, off by default (RFC 0366 build step 2)

- `EconWorld::with_currencies` opens a mint and a financier account per currency after the existing accounts, holds every rate e_c and expectation m_c at 1 (tagged snapshot section after capital), and moves each non-numeraire currency's balances onto its own mint. Real allocation is bit-identical to the layer off; no golden moves. Per-currency conservation holds from the start; it holds every tick once border conversion lands (build step 3).

### d_0 at the smallest linked distance for every class (ADR 0412, #684)

- `epsilon::class_offsets` returns the smallest linked `ln d_AB` per theta class; the trade-weighted mean, the floor retry, `product_misses` and the pair weights (`Targets::weight`, `PackData::weight`) are gone, since `(1 + nu) D >= 1` holds by construction. `floored` in the fit's files now lists every class with a linked pair. The trial cache key changes, so older trial caches are not replayed. No golden moves; the committed d5e2 fit and its `ln_d0` apply as before.

### Fit record d5e2 and the fitted theta_2 (#667)

- `crates/ceteris-calibrate/fits/epsilon-d5e2.json` holds the Mac fit (epsilon 0.39003, theta_2 9.0531). `epsilon::read_fit` returns a `FitFile` with `theta2`; `calibrate --epsilon-from` refuses a fit whose theta_2 is not the inputs' (static digest).
- `GOOD2_THETA_FITTED` and `TradeParams::fitted()` carry 9.0531; the default and the fixture stay at 9.27, so no golden moves. The fixture's x10 border shock outcome is a knife-edge in theta_2 (#673). Pack export and run entry points do not yet take `fitted()`; they need a real pack to verify.

### BEHAVIOUR: good 2 takes its own theta class (RFC 0355 draft, #595)

- N_CLASSES 4 to 5: coal and other mining is class 3 at theta 9.27 (`GOOD2_THETA`, Mac fit; refit after #619), fuels class 4 at 16.91; classes stay ordered by theta. `friction_groups` is now the
  theta classes (ADR 0276's per-good split removed).
- Fixture goldens move: `p2-econ.txt`, `p3-workbench.txt`, the committed fixture export, reference
  and calibration, BALANCE re-derived (ADR 0299, residual 1e-13), the rationed-cell and held-chain
  expectations in `p2_properties.rs`. Column-factor tolerance 1e-9 to 1e-7, nu independence 1e-12 to
  1e-10, H2 skips classes under eight crossings.
- `calibrate` fits theta_2 jointly with epsilon, good 2's class held at scale 0; theta_2 is refitted at the other classes' current s_c and nu in each pass of the trial's scale loop (RFC 0355 D5).
- The epsilon fit's preflight reports a crossing pair without a finite ln distance (no distance cost, left out of d_0, as every earlier fit treated it) instead of refusing the fit; the real pack has one (crossing 19, countries 0 and 12).
- The theta_2 fit reads a probe whose Sinkhorn has no balanced scaling (flat residual) as past the root instead of failing the fit (RFC 0355 D5).

### perf(calibrate): the scaling's sweep runs its goods in parallel (bit-identical)

- `steady::sinkhorn_with`: each good's sweep (weights, kernel sums, balance) runs on the rayon pool
  and the goods are combined in good order; `Model::{origin,destination}_sums_good` are the
  per-good sums. No output moves: digests of the scalings and the fixed point equal main's at 1, 2,
  4 and every thread. `RAYON_NUM_THREADS=1` is the serial loop. Anderson mixing stays serial.
  Kernel legs must be sorted by good (`Model::new` refuses others).
- Test: `parallel_sweeps` (fixture; small pack with `--include-ignored`).

### fix(calibrate): an epsilon scale left at 0 is re-solved (#622 findings)

- `epsilon::trial`: a class left at s_c = 0 by an unsettled solve stays in the s_c solve after its
  nu refits above zero, instead of ending with s_c = 0 and nu > 0. Test: `is_pinned` selection.
  The trial's selection could not be provoked on the fixture, so the pin is on the selection rule.
- Test: d_0 is the trade-weighted mean of ln d (`d0_is_the_trade_weighted_mean_of_ln_distance`).
- The infeasibility message is typed and pinned by #643.

### feat(app): branch manager panel (W1, #204)

- View > Branches (key B) opens the branch manager: the tree of branches, the cursor and its state
  hash, fork at the cursor, seek, run to tick, switch branch, and the edit log with source and god
  flag. Every button sends a registry line (`branch.fork`, `branch.switch`, `time.seek`,
  `time.run-to`); the field takes a registry line on Enter. The session runs on its own thread
  (`workbench::Host`) over `CETERIS_SCENARIO` if set, else a new scenario with pack hash
  `unpinned`. The map does not follow the cursor yet, and edits are not yet added from the UI.
  Test: registry lines through the host give the hashes of a headless workbench.

### BEHAVIOUR: the fits' data state carries stage 1's rebates and final demand balance (#622)

- `steady::data_state_spending`, where the border friction, the epsilon scale and the epsilon fit
  read their moments, had no tariff rebate and no final demand balance (ADR 0318), which the
  calibrated state has. It is now the calibration's passes with the buyer prices held: rebates at
  stage 2's origin prices and PIGL weights on the balanced shares. Small CI pack: good 2's
  cross-border share at the fit's state was 0.08823 against 0.09079 calibrated and is now within
  2e-6 of it; fixture: pooled distance coefficient off by 2.5e-2, now 1.1e-4 (what is left is the
  buyer prices held at posted prices 1).
- The spending now depends on nu, so `border::fit_border_nu` alternates the fit and the spending at
  the fitted nu until nu settles (`STATE_TOL`; a group whose target is out of reach in a round is
  held at its bracket end and fails only once settled), and `data_state_shares`, `data_state_parts`
  and the epsilon trial take the spending at their nu (`border::spending_at`). A class at nu 0 and
  scale 0 no longer keeps its epsilon-0 share under the other classes' cost: rebates and the
  balance move with it, as in the calibrated state.
- Fitted nu, s_c, epsilon and theta_2 move on the pack (owner-side refit). Fixture goldens do not
  move. A fit costs several times more (one data state per round and per scale evaluation).

### BEHAVIOUR: data-state spending inverts the PIGL weights at its buyer prices (#619)

- `steady::data_state_spending`, which the border friction and epsilon fits evaluate at, inverted
  the PIGL weights at prices 1 for traded goods and spent at the base buyer prices, so every cost
  in a buyer price moved households off the data's final demand shares. With epsilon on, the other
  classes' distance cost lowered the cross-border share of a class held at nu 0 and scale 0 (good
  2 on the pack: 0.0033 below its target at epsilon 2). The weights are now inverted at the buyer
  prices spent at (`Inputs::pigl_weights_at`). Fixture: the shift at epsilon 2 goes from -1.6e-4
  to -2e-6 (what is left is price geography within countries); good 2's share at nu 0 and epsilon
  0 moves from 0.05549 to 0.05611.
- Fitted nu, epsilon and theta_2 move on the pack (owner-side refit). Fixture goldens do not move.

### Cloud calibration runner

- `ceteris calibrate --pack DIR --fit-cache DIR` stores each epsilon-fit trial on disk (f64 as hex
  bits) and replays it on a rerun; results are bit-identical to an uncached run. `scripts/cloud/`
  holds the setup and detached-run scripts, `docs/cloud-runner.md` the runbook.

### BEHAVIOUR: log-distance crossing friction (ADR 0272, #212, #559)

- `ceteris calibrate --pack` fits the dark distance cost epsilon (P158) jointly with the border
  friction nu by default (`--no-epsilon-fit` keeps the old calibration; `--fit-epsilon` fits and
  writes `epsilon.json` only), solves the steady state at it and writes `econ_calib_distance` and
  `econ_calib_distance_class`. `EconInputs::from_pack` reads them into `Network::pair_distance`;
  `write::read_reference` applies the same cost, in the order distance then nu.
- `PairDistance::ln_rel` is one vector per theta class (each class has its own `d_0`, a class whose
  `(1 + nu) D >= 1` fails taking its smallest linked distance); the digest encodes it.
- Real-pack fit on main 50c2b49: epsilon 0.3723, the pooled distance coefficient -0.4721 at
  epsilon 0 to -0.7513 against the data's -0.7512; only class 1 of the four held-out class
  coefficients is within 2 s.e.
- Fixture goldens do not move: tables without the distance files run as before. Pack goldens move
  with the first recalibrated tables (owner-side).

### Capital pipelines in the tick (ADR 0204, #534)

- `EconWorld::with_capital`, off by default: system 234 steps one `investment::Pipeline` per
  enterprise each tick, fully filled, from a fixed order per tick (a stand-in for the 7.4 logit).
  Tagged snapshot section after the state cells one; goldens unchanged with the switch off.
- Production reads the capital (RFC 0351, ADR 0366): A is scaled by `(K/K0)^(1-s_L)`, K0 the stock
  at switch-on. Off by default, so goldens do not move. The order rule is replaced by RFC 0449.

### Calibration stops at its rounding floors (#552)

- PIGL inversion: each split's secant meets the smaller of its two categories' aggregates, so the
  sum-over-pops rounding lands on the large one. `--no-border-fit` stopped on country 222, whose
  services share missed by up to 1e-11 and never settled.
- Sinkhorn: a residual stalled for the 20-sweep window within every good's rounding bound,
  1e-13 + eps (2L + 2T + D_g + 4.5) (`steady::summation_depth`), also ends the scaling. Storage-on
  calibration held at 1.599e-13 to the 100,000-sweep cap. Goldens unchanged.

### State energy cells in the tick (ADR 0278, #533)

- `EconWorld::with_state_cells`, off by default: each enterprise's state share (at least 5% of
  its cell's 2000 value added) of its positive payout goes to its country's government account
  under DIVIDEND instead of the pop pool, before the foreign split. Tagged snapshot section after
  the energy one; goldens unchanged with the switch off. Pack shares and the 7.4 investment logit
  wait.

### Energy policy wedges in the tick as system 233 (ADR 0278, #532)

- `EconWorld::with_energy_policy`, off by default: per-unit wedges on B06, C19 and D held for the
  run. Households choose at market price plus wedge; excise and subsidy settle between buyers
  (by planned units) and the government account under TAX and GOV_TRANSFER, on units sold at
  province markets (origin basis). Tagged snapshot section after the fiscal one; goldens
  unchanged with the switch off. Shortcuts in #546.

### BEHAVIOUR: government ledger accounts and the fiscal system 232 (ADRs 0359 to 0363, RFC 0349)

- Every world opens one wide government account per country after the foreign account (ADR
  0359); with the fiscal system off it stays at zero and nothing posts to it. The extra accounts
  move every state hash once: `tests/golden/p2-econ.txt` and `tests/golden/p3-workbench.txt`
  re-blessed for that alone.
- System 232 (`EconWorld::with_fiscal`, off by default): taxes under TAX (Flow 12), corporate
  from the profit pool at E4, income, payroll and VAT from pops after E4 (ADR 0362); spending to
  pops as GOV_TRANSFER (Flow 13) by population (ADR 0361); interest as GOV_INTEREST (Flow 14)
  by dividend share; the deficit leaves the account negative by the debt (ADR 0363).
  Shortcuts in #546.

### BEHAVIOUR: largest income-effect weight the household shares allow (ADR 0313, RFC 0304)

- PIGL inversion: z = min_c Omega_c / theta_c, the binding category's omega 0; omega_A = 0
  wherever it fits, so the fixture and every country that inverted before keep their weights and
  hashes. On the rebuilt C6 pack six countries bind on M (NGA, ETH, GHA, TCD, MOZ, TZA).
- Calibration pass cap `MAX_PASSES` 100 to 300 (an iteration cap): the C6 pack settles at pass 187.
- Reference equilibrium: profits by dividend share, the foreign-owned part of a positive profit
  to the host's owners (ADRs 0104, 0310), as the simulator and the calibration.
- `tests/golden/p2-pack.txt` re-blessed for the C6 calibration tables (scratch pack; the owner's
  installed pack is unchanged).

### BEHAVIOUR: trade imbalances as transfers, r_g removed (ADR 0100, RFC 0308 D1 to D6)

- Each country receives D_c = s_c Y each tick from one world transfer account (Y last tick's
  world income), paid to its pops by income after the rebates; the account nets to zero every
  tick (`end_tick`). S22 `EconParams::transfers`: `FixedShares` (default, the 2000 shares),
  `ObservedPath` (2000 to 2024, 10-year half-life after) or `Off`. Inputs without shares run
  alike under all three, state hashes included; the switch enters the static digest and the
  snapshot only where some share is nonzero.
- Pack: `econ_countries` gains `ca_2000`, `ca_missing`, `transfer` and `transfer_2000` to
  `transfer_2024` from WDI BN.CAB.XOKA.CD (pinned); missing current accounts at 0, the world
  discrepancy spread pro rata to GDP (ADRs 0319, 0321, 0300). A pack without them loads with no
  transfers, so the installed pack does not move until the C6 rebuild.
- Calibration: no r_g. V and VA stay at the data; each pass balances every country's traded
  final demand biproportionally (`balance::balance`, ADR 0318) and stage 4 inverts PIGL on the
  balanced shares at income + D_c (ADR 0320). The summary and the tables' metadata report
  `column_factor` (the residual of the old r_g), `balance_residual` (the scaling's r_g - 1) and
  `balance_mu`; `r` is gone. The export writes `countries.transfer` only where transfers are on.
- Fixture (ADR 0299): its traded VA is scaled by the r_g its calibration solved before
  (`fixture::BALANCE`), so it is balanced at D_c = 0. Goldens re-blessed: the fixture export
  (`enterprises`, `provinces`, `pigl_check`, `params.json`, which also gains `transfers`), its
  calibration and reference, and `tests/golden/p2-econ.txt`. The calibrated state is the one
  before to rounding (column factors 1 within 1.1e-14, 26 passes against 27; every table
  within the iterative tolerance) except the PIGL within-pop dispersion (up to 1.27e-2) and
  scale (8.7e-4): the dispersion is fixed by the data state's between-pop incomes, which the
  scaled VA moves, and lambda follows it. The data-state reference solution moves with the
  inputs.

### BEHAVIOUR: snapshot format 3, interventions replay on seek (RFC 0285)

- Snapshots open with the inputs digest without the network, the network's digest and both
  parameter sets, then the same dynamic state as before; `Sim::intervene` records between-tick
  edits that seek replays; `EconWorld::set_params` and `set_trade_params` join `set_network`;
  a restore rebuilds the kernel and layout where the snapshot's network or parameters differ.
- Goldens re-blessed: `tests/golden/p0-toy.txt` (format number) and `tests/golden/p2-econ.txt`
  (format number and header). The fixture's dynamic state is bit for bit main f3bd6a3's at ticks
  12, 600 and 1200 (ledger, markets, pipeline and every column hashed apart from the header).
  No pack golden moves.
- `ceteris run --data-state` refuses an uncalibrated pack; `EconInputs::from_pack` refuses a
  P2 pack whose `econ_goods` coverage differs from `TradeParams::coverage` (P02).

### BEHAVIOUR: P154 rescaled to the borrowed P04c (ADR 0269, owner ruling 2026-10-31)

- Class 3's bulk sea multiplier is 0.017, 2.05e-4 / 0.0121, so its sea cost per tonne-km stays
  at the sourced UNCTAD slope; at 0.026 it would sit 1.51 times above it on the new P04c. The P9
  range for sea per road is 0.05 to 0.20.
- Goldens re-blessed: the fixture export (`legs`, `kernel_crossing`, `provinces`, `params.json`
  for class 3 only), its calibration and reference, and every `tests/golden/p2-econ.txt` hash
  (the inputs digest carries the bulk legs). The pack goldens move with the next pack build.

### BEHAVIOUR: P04 mode cost ratios borrowed from BTS 2000 (ADR 0269)

- P04a-d default to road 0.10, rail 0.0164, sea 0.0121 and air 0.537 USD per tonne-km: road at
  the prior, the others at BTS 2000 freight revenue per ton-mile over the truck row (National
  Transportation Statistics Table 3-21). Against the placeholders rail falls to 0.41 times, sea
  rises to 1.51 times and air falls to 0.67 times; least-cost paths shift towards rail. The PPML
  estimate of ADR 0022 is a diagnostic only.
- Every pack golden that prices edges moves (`tests/golden/p1-geo.txt` and the econ pack
  goldens); they are re-blessed on the B8 pack, not here. The P2 fixture prices its legs
  directly and does not move.

### ACR criterion graded per province (ADR 0268)

- The flow window records each province's absorption at origin prices; `benchmark::Outcome`
  carries province income, buyer prices and home shares. `acr_io_province` and
  `welfare_province` reduce the input-output ACR formula and the real income change from
  provinces with base income weights; the report prints them beside the country forms with
  the per-country gap. The flow window is scratch: no golden hash moves.

### Real GDP check on benchmark economies; current WDI price level (ADRs 0290, 0289, RFC 0282 D8 and D9; C1f, built, not installed)

- RFC 0282 rulings, Antonio, 2026-11-01: D8 A (gate ADR 0098's real GDP check on the 31 ICIO
  economies whose PWT 2000 price level is a benchmark, at 10%, on totals; report the other 48 with
  PWT's `i_cig`); D9 A (D1's WDI fallback is current WDI's implied level, GDP over GDP per person
  at PPP times population, not the WDI Database Archives file of PA.NUS.PPPC.RF).
- P160: the check's 10%, the measured agreement of two vintages of the same benchmark PPPs.
- Real GDP check, now against NY.GDP.MKTP.PP.CD (new validation file): 31 of 31 benchmark economies
  within 10%, 23 within 5%, the UK largest at 1.093; Cyprus 0.967 (0.708 per person). All 79: 35
  within 5%, median 0.955, slope 0.0523, correlation 0.267.
- WDI fallback: NY.GDP.PCAP.PP.CD moves from `validation.toml` to `fetch.toml`; PA.NUS.PPPC.RF is
  dropped. Sources: PWT 181, WDI 21, donor 40 (was 15 and 46); no WDI level is rejected.
  Afghanistan, Andorra, Greenland, Nauru, East Timor and the US Virgin Islands move from the donor
  to WDI. 21 levels move, Somalia most (0.095 to 0.827). p_c 0.127 (Tajikistan) to 1.80
  (Bermuda), GDP-weighted mean 0.912.
- A scratch `pack build --econ-only` moves `econ_countries` only (`price_level`,
  `price_level_source`). No fixture golden moves; the installed pack is unchanged until
  reinstall.

### Price level of domestic absorption (ADR 0317, RFC 0282 D7; C1e, built, not installed)

- RFC 0282 D7, Antonio, 2026-11-01: PWT 11 pl_da (domestic absorption, C + I + G) over the US's
  replaces pl_gdpo as p_c's primary source. The first answer, pl_gdpe, was void: PWT 11 has no
  such series.
- Screen refit: ln p = -2.6571 + 0.2453 ln y over 180 economies (R2 0.611), residual fences
  -1.198 to 1.188; PWT rejects Somalia only, so Bermuda (1.80) and the Turks and Caicos (1.21)
  take PWT; WDI's Kosovo (0.149) now falls to the donor. Sources: PWT 181, WDI 15, donor 46. p_c
  0.095 (Somalia) to 1.80 (Bermuda), GDP-weighted mean 0.911 (was 0.897); 226 of 242 move.
- Real GDP check: 34 of 79 within 5% (was 32), median 0.950, slope 0.0509, correlation 0.260;
  pinned, reported, not enforced (the pack's GDP equals WDI's, so the misses are PWT against WDI
  PPPs).
- A scratch `pack build --econ-only` moves `econ_countries` only (`price_level`,
  `price_level_source`, `price_level_imputed`). No fixture golden moves; the installed pack and
  its golden (`tests/golden/p2-pack.txt`) are unchanged until reinstall.

### Donor use tables balanced to domestic use; the real GDP check (ADRs 0284 to 0286, RFC 0282; C1d, built, not installed)

- RFC 0282 rulings, Antonio, 2026-11-01: D4 A (the run's world price index keeps local goods;
  no code change, ADR 0284), D5 A (ADR 0098's real GDP check reads NY.GDP.PCAP.PP.CD, ADR 0285),
  D6 A (RAS of the donor's use table to domestic use, ADR 0286), which supersedes D3.
- `ceteris_pack::econ::icio::impute` balances the donor's [Z | F] of each imputed economy with its
  own VA and BACI 2000 trade (`read::baci::trade_by_good`, new) to rows X + M - E, columns X - VA
  and final demand VA + M - E, 1e-10 in at most 200 passes (`ras::balance` now takes any shape and
  returns its passes). 87 economies balanced (10 to 56 passes, worst residual 1.0e-10); 48 keep the
  donor's table for a negative domestic use, 15 for no BACI trade. `econ_countries` gains
  `io_basis` (`icio`, `ras`, `donor`). The build summary reports the imputed VA against ICIO ROW:
  1,014,073 against 1,019,231 million USD.
- The real GDP check is a pack test (`real_gdp_per_person_against_wdi_ppp`, PP.CD pinned in
  `validation.toml`, source `wdi-ppp`): 32 of 79 ICIO economies within 5%; ADR 0098's 5% does not
  hold and is not gated.
- A scratch `pack build --econ-only` moves `econ_countries` and `econ_io` only. No fixture golden
  moves; the installed pack and its golden (`tests/golden/p2-pack.txt`) are unchanged until
  reinstall.

### Price levels from PWT, WDI and the donor (ADR 0282, RFC 0282; C1c, built, not installed)

- `econ_countries` `price_level` p_c: PWT 11 pl_gdpo over the US's (179 pack countries), else
  WDI PA.NUS.PPPC.RF over the US's of the same year (17), else the donor's (46);
  `price_level_source` (new) names it and `price_level_imputed` is set where it is not PWT's.
  Values are screened by Tukey's far-out fences on the residuals of the Penn effect fitted on
  the PWT levels (ln p = -2.7317 + 0.2517 ln y, 179 economies, fences -1.198 to 1.169): rejected
  PWT Bermuda, Somalia, Turks and Caicos; WDI unit errors such as New Caledonia 0.027 and the US
  Virgin Islands 0.117. p_c runs 0.095 (Somalia) to 1.42 (Japan).
- ADR 0098's rescale to 1999-2001 exchange rates is dropped (ADR 0283); values stay at 2000
  market rates.
- A scratch `pack build --econ-only` moves `econ_countries` only. No fixture golden moves; the
  installed pack and its golden (`tests/golden/p2-pack.txt`) are unchanged until reinstall.
- RAS of donor tables stays unwired: the ruled row targets are negative for 321 rows of 122
  economies (RFC 0282, D3 and D6).

### The goods count is a pack value (P3 G2)

- `ceteris_trade::Goods` holds the rows of `econ_goods` (names, traded prefix, storable flags,
  tariff groups, PIGL categories); `TradeParams` and `EconInputs` carry it, and every
  goods-indexed array is sized from it (`Vec`, or `ceteris_core::rows::Rows` for rows of goods).
  The compile-time `N_GOODS`, `TRADED`, `STORABLE`, `CATEGORY` and calibrate's `N_TRADED` are
  gone; `goods::p2` keeps P2's values for the fixture, the defaults and tests.
- No golden moves: the inputs digest adds the goods table only where it differs from P2's.

### Local base price p_c (ADR 0098; C1b, p_c = 1 until the source is ruled)

- `econ_countries` gains `price_level` and `price_level_imputed`, written 1 and true for every
  country (the source rule waits on the owner); packs without the column load at 1.
- Econ: `Countries::price_level` and `EconInputs::set_price_levels`. Local goods start at p_c
  (base price, market price, PIGL inversion prices); local enterprises have A = 1 / p_c and
  coef = a_kg p_o / q, a_VA = 1 - sum coef q / p_o, so values, cost shares and the base point
  are the data's. The inputs digest adds p_c only where some country's is not 1.
- Reference: reads p_c as the base price of local goods (`Inputs::data_state_price`), in the
  coefficients, a_VA, the PIGL inversion and the solve's start.
- Calibration: local goods stay at p_c through the passes, stage 3 and the tables; the
  normalization of each traded good's prices is unchanged (traded goods only); the block gain
  divides a household's local spending by the value of the cell's output.
- No golden moves: with p_c = 1 every quantity is bit for bit the one before.

### Pack build: ADR 0098 source corrections (C1; built, not installed)

- Gini: SWIID first (178 countries), WDI fallback (none needed in 2000), else the donor (64);
  `econ_countries` gains `gini_source`. 197 Ginis move, at most 0.177 (Malawi 0.658 to 0.481;
  India 0.277 to 0.430).
- National population from UN WPP 2024 where WDI has none: Western Sahara 811 to 271,943
  (its VA 1.05 to 352.6 million USD), Taiwan +0.38%, and 12 small territories; Cook Islands
  province 710 and St Helena province 3504 rise above the working-age floor (provinces with VA
  4,368 to 4,370).
- Anguilla and Montserrat take Latin America and Caribbean donors (Mexico, Brazil; were Croatia,
  Latvia). Venezuela ranks donors by WDI income (`wdi_not_pwt`; donor Peru to Chile).
- A scratch `pack build --econ-only` moves `econ_countries`, `econ_io`, `econ_provinces` and
  `econ_pops`; `econ_goods`, `econ_tariffs`, `gateways` and `econ_home_shares` do not. World VA
  3.216259e7 to 3.216321e7 million USD. The installed pack and the goldens do not move (C6).

### BEHAVIOUR: the 2000 pack reinstalled with ADR 0281's extraction VA and the Sinkhorn pin (B10)

- Owner, 2026-11-01: ADR 0281 option A. A full pack build of c382cbf (owner-side, GEOS 3.15;
  dbda425 changes only docs) rewrites `manifest.json`; `pack build --econ-only` writes the
  tables but not the manifest.
  Every P1 table is byte-identical to the installed one (`p1-pack.txt` does not move).
  `econ_countries` and `econ_provinces` move (VA columns of the rent economies outside ICIO,
  ADR 0281); the other econ tables do not.
- Calibrated at dbda425 with the pinned Sinkhorn (ffa7a62): nu 2.60516, 0.80014, 0.39731,
  good 1 0.046059 (was 0.065907), good 2 0 (clamped); 70 passes, last change 8.39e-14,
  Sinkhorn residual 8.70e-14. The six tables equal B9's scratch calibration bit for bit.

Goldens re-blessed: `p2-pack.txt` (econ_countries, econ_provinces and the six calibration
tables; econ_io moves in the golden only, as the manifest had kept its pre-ADR 0270 digest since
B8b installed the 0270 table without rewriting the manifest). `p1-pack.txt`, `p1-geo.txt`,
`p2-econ.txt` and the fixture goldens do not move.

### BEHAVIOUR: a labour target at its input cap is not cut by it (ADR 0266, B9; option A, owner, 2026-11-01)

- `Scratch::short` marks an input as binding when the target without the cap exceeds the cap by
  more than `SCARCEST` (1e-9 relative, `systems::cap_cuts`), the tie margin of
  `scarcest_inputs`; it was `f > cap`. Frictionless and rationed, the marginal enterprise's
  target equals its cap up to the rounding of two closed forms, so the split order rule was
  decided by rounding. Numerical, not a parameter (econ SPEC, Effective demand for inputs).
- Default runs do not move (fixture 120 ticks bit for bit). The fixture's frictionless run
  moves from the first tie: after 120 ticks flows by up to 3.5e-5, prices 5.3e-6, wages 4.3e-6.
  `homogeneity_of_degree_zero` holds frictionless over 120 ticks again (6 before).

Goldens: none re-blessed. `p2-econ.txt`, `p2-as-built-rule.txt` and `p2-pack.txt` are default
runs or tables; `p2_acceptance` passes on the installed pack.

### BEHAVIOUR: the Sinkhorn sweep pins the level of ln w from below too (B9 review)

- `steady::sinkhorn` shifts each good's ln w by its largest before every sweep; the largest
  started at 0, so a level below 0 was not shifted and carried through the sweep (a start at
  -1,000 underflowed w to 0 and stopped at sweep 1). It starts at -infinity now
  (`sinkhorn_pins_the_level_of_the_weights` adds the -1,000 start). The fixed point is the
  same; the mixing takes other rounding.
- Fixture: settles at pass 27 (last change 3.49e-14; 3.06e-14 before); 57 of 80 columns move,
  the largest pipeline units 3.4e-13, lead 2.4e-13, all within the iterative tolerance.
- 2000 pack (scratch recalibration, not installed): the same fitted nu, 71 passes (last change
  8.57e-14, Sinkhorn residual 8.70e-14, 1,659 s); against the installed tables 61 of 80 columns
  move, all within the iterative tolerance (pipeline units 3.6e-10, lead 1.9e-11, merchant
  stocks 6.4e-13), the same size as B8e's move.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: every table. `p2-pack.txt` (the installed tables),
  `p2-econ.txt`, `p0-toy.txt`, `p1-pack.txt` and `p1-geo.txt` do not move.

### Added: `ceteris air-share`, P04d from 2000 air shares (ADR 0277)

- `ceteris_calibrate::air_share` fits the air to road cost ratio to the air share of US 2000
  general imports by origin and traded good, through the kernel's gateway-pair sum, by a
  Bernoulli quasi-likelihood with errors clustered by country pair (geo SPEC, Air rate from mode
  shares). Nothing reads its output yet; P04d lands at the next goldens re-bless.
- The EU15 2002 mode shares are hindcast to 2000 (2000 HS6 values from DS-045409, plus the US
  2000-2002 log-odds change by good) and pooled with the US (`--set pooled|us|eu`).
- `dta::read_dta` reads Stata format 118 (Schott's US import files);
  `read_hs_cpa_version` reads the BTiGE key for HS 1996 and HS 2002. No golden moves.

### Least-iceberg leg paths per good (ADR 0279; off by default, no golden moves)

- `TransportParams::path_choice`: `Freight` (S05 as built, the default) or `Iceberg`. Under
  `Iceberg` every kernel leg of a traded good takes the path minimising w_g c + lambda_g h / 24
  (`ceteris_geo::paths::shortest_by` at kappa_g = lambda_g / (24 w_g)), one leg set per
  distinct (kappa, bulk rate) in `Network.good_legs`; `country_costs` follows the same choice.
- Ablation on the 2000 pack, each setting calibrated on its own legs: V1 from the perturbed
  steady state (seeds 20 to 22) passes on both (largest price gap at tick 1200: 1.94e-4,
  1.54e-4, 1.24e-4 Freight; 1.92e-4, 1.52e-4, 1.23e-4 Iceberg); H2 theta by class recovers every
  theta_c on both; the 100-year P2 gate passes on both with no violation; the H2 distance
  elasticity (diagnostic) is -0.454 Freight, -0.449 Iceberg. Fitted nu 2.594, 0.800, 0.395,
  0.066, 0 Freight; 2.610, 0.871, 0.407, 0.068, 0 Iceberg (75 passes, 25.7 min). At P04d's
  current default good 6 flies on 5.1% of crossings (4.0% by gateway mass) against 0.33%
  under Freight; goods 0 to 5 within 0.3%. The default stays `Freight` (ADR 0279: it flips
  with ADR 0277's P04d).
- `kernel_build` 119 ms (Freight) and 121 ms (Iceberg) against the 2 s budget;
  `network_from_graph` on the pack 3.08 s (Freight) and 13.7 s (Iceberg; benches
  `network_freight`, `network_iceberg`, `kernel_build_iceberg`).

### Storage order by partial adjustment (ADR 0280; storage off by default, no golden moves)

- The competitive-storage order is b = max(delta S + lambda (S* - S), -(1 - delta) S), S* = s D
  max(0, 1 + pi^e / (zeta (k + delta))), lambda = psi zeta (k + delta) / s (Lovell 1961; owner,
  2026-10-31), in place of ADR 0091's delta S + psi D x with the convenience yield z^-zeta.
  lambda is derived from psi (0.144, 0.15, 0.05, 0.067 a month at the approved values); the
  linearisation at the steady state is unchanged (`partial_adjustment_keeps_the_storage_loop`).
  A stockout peaks below the flow-clearing price (fuels 0.057 against 0.062; 0.600 before) and a
  market without output or buyers releases its stock instead of bidding its price up.
  `TradeParams::storage_return` is replaced by `storage_adjustment` and `storage_target`.

### BEHAVIOUR: calibration passes settle to 1e-13 (P159, owner, 2026-10-31; B8e)

- `steady::PASS_TOL` 1e-12 to 1e-13 (register P159). Stage 5's check (1e-12) compares Q, settled
  at the last pass's values, with D, the orders those values' spending gives; its gap is about
  3.8 times the last pass change plus about 3e-13 of rounding (B8d: 1.34e-12 at a last change of
  3.55e-13 on the B8 pack), so the tolerance must be at most 1.8e-13. Nothing else changes.
- Fixture: settles at pass 27 (change 3.06e-14; before at pass 24, 8.0e-13); every column within
  the iterative tolerance of the old tables (largest move pipeline units 3.2e-12).
- 2000 pack (manifest 3c7895d1... unchanged, recalibrated at e9099a9): the same fitted nu
  (2.5940, 0.8002, 0.3954, 0.06591, 0 clamped), 71 passes (68 before), last change 8.39e-14,
  Sinkhorn residual 9.06e-14, 24 min. Against the old tables all 80 columns are within the
  iterative tolerance (largest moves: pipeline units 3.6e-10, lead 1.9e-11, merchant stocks
  1.0e-11). The old tables are in the Trash.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: every table (the later pass).
- `tests/golden/p2-pack.txt`: the six calibration tables. The econ tables, `p2-econ.txt`,
  `p0-toy.txt`, `p1-pack.txt` and `p1-geo.txt` do not move.

### BEHAVIOUR: data-state merchant stocks at coverage times own base output (B8e)

- The data state's merchant stock of each active traded cell is s_g Y0, coverage times the
  origin enterprise's own base output (Y0 = A VA0 / a_VA), not coverage times the orders one
  month of base demand placed there at prices 1 (econ SPEC, Initial state; owner,
  2026-10-31). At prices 1 the origin weights are the kernel alone, so tiny economies held
  months of the world's orders and sold them at tick 1: Pitcairn's pops got 58,800 times their
  money, Western Sahara 10,100, and North Macedonia's sale ended in pop debt and eight provinces
  at a zero wage (B8d). A calibrated start does not change (`start_steady` is untouched; its
  stocks are the calibration tables').
- New test `a_tiny_economy_has_no_tick_one_windfall` (the fixture's island at 1e-4 of its size:
  1.88e7 against a bound of 2.29e4 before, now within it), and `world_starts_in_the_data_state`
  checks s_g Y0.
- The fixture's world orders about twice its base coal output at prices 1, so its coal stocks
  are now about half: the frictionless run is held by coal in 87 province ticks of ticks 1 to
  11 (3 before), up to 0.81 above u*. `frictionless_unemployment_is_the_natural_rate` lists
  them; `local_chain_terminates_on_cycles` now binds at tick 1 in every mainland province but
  13 and 18 (held at 0.59 and 0.60 of base output by coal), at most 2 passes over 120 ticks
  (14 before), and checks local input use with the Leontief invariant's drain term (a residue
  user of 3.8e-79 misses by 2.1e-12 of it); `homogeneity_of_degree_zero` compares the
  frictionless run at tick 6, since at tick 7 the scaled run decides two target-equals-cap ties
  of ADR 0266's split order rule otherwise (16% apart in employment from tick 8).
- Full pack, storage off, V1 from the data state: frictionless price gap 0.762 at tick 1,200
  (Taiwan province 3903 good 9; Paraguay 0.723, Albania 0.403), 0.670 at 3,600 (Taiwan, Albania
  0.368), 0.295 at 6,000 (Albania only; next Malawi 1.9e-3); default 9.29e-3 at 1,200 (Malawi;
  it passes V1's 1% there), 1.4e-7 at 3,600, 8.2e-8 at 6,000. Pitcairn 1.3e-2, 2.5e-4, 2.2e-4
  frictionless (was 1.31e3 at 1,200); North Macedonia's wages 0.984 to 1.085 of the reference
  at 1,200, 0.9996 to 1.0008 at 6,000 frictionless (was 0 in eight provinces).

Goldens re-blessed:

- `tests/golden/p2-econ.txt`: every hash from tick 0 (the merchant stocks are state). The
  hashes are the same at 1, 3 and all threads. The calibration tables, `p2-pack.txt`,
  `p0-toy.txt`, `p1-geo.txt` and `p1-pack.txt` do not move.

### BEHAVIOUR: the 2000 pack's calibration tables recalibrated with the pinned Sinkhorn (B8d)

- The installed calibration tables came from code before the Sinkhorn level pin (B8c). They are
  recalibrated at b1786a7 from the same pack (manifest sha256 3c7895d1... unchanged): the same
  fitted nu (2.5940, 0.8002, 0.3954, 0.06591, 0), 68 passes, change 3.59e-13, Sinkhorn residual
  9.9e-14. Against the old tables every column agrees within the iterative tolerance (largest
  relative moves: pipeline units 2.3e-11, input stocks 3.9e-12, wages and w0 1.2e-12). The old
  tables are in the Trash.

Goldens re-blessed:

- `tests/golden/p2-pack.txt`: the six calibration tables. The econ tables, `p1-pack.txt` and
  `p1-geo.txt` do not move.

### Changed: V1 runs three perturbation seeds; B8 pack figures

- `v1_full_pack_from_the_perturbed_steady_state` runs seeds 20, 21 and 22 and fails if any
  misses (price 1.939e-4, 1.536e-4, 1.245e-4 on the B8 pack). Figures of the B8 pack (H2
  -0.4539 reported, per-class H2 passing, 4,368 provinces with value added, Sudan at export
  provinces 3281 to 3307, pack 3455 to 3481) are in the econ SPEC (P2 gate, Measured) and ADRs
  0263, 0265 and 0267; they replace the stale split-pack figures listed under the main merge
  below.
- `steady_state.rs`'s Omega share check compares countries with pops only (ICIO territories
  with no economy province have an Omega row and no spending).

### Fixed: the Sinkhorn level is pinned; the pack world calibrates at its fitted nu (B8c)

- `steady::sinkhorn` takes the map at the shifted weights and returns each good's largest ln w
  at 0. The scaling fixes ln w only up to a level per good, and the mixing and the warm start of
  the next pass moved it freely: at the export's nu 0.3 coal and mining's level reached 532 by
  pass 3, where one unit in the last place of ln w is 1.1e-13, and pass 9's residual froze at
  1.208e-13 until the 100,000-sweep cap (a rounding floor, not conditioning). The tolerance is
  unchanged.
- `ceteris-calibrate --test steady_state`'s pack world was the export at the data state's P05
  defaults (0.3 for every good), not at the installed calibration's fitted nu, so it solved
  another economy than the installed one; it now applies the calibration's `border_nu`
  (`write::read_border_nu`). B8b's "same nu, different start" was this.
- No golden hash moves. The fixture calibration moves by at most 4.1e-13 relative (inside the
  committed tables' iterative tolerance; the tables are not re-blessed). The pack calibration at
  ADR 0276's nu has the same pass history (68 passes, change 3.55e-13 against 3.18e-13) with
  51,297 sweeps against 41,022; the installed tables are not recomputed.

### BEHAVIOUR: the 2000 pack rebuilt and recalibrated on pre-P3 B (B8)

- `data/packs/2000` is the full pack build of 82d411f (ADR 0251's whole provinces, gateways
  600: 286 port, 171 airport, 143 land) with the econ tables rebuilt at 46532ba (ADR 0270's
  extraction column) and calibrated at calibration format 10 with the border friction per
  friction group (ADR 0276): nu 2.5940 (class 0), 0.8002 (class 1), 0.3954 (class 2), 0.06591
  (good 1), 0 (good 2, clamped: ICIO target 0.2583 above the model's 0.2198 at nu 0). The
  calibration settles in 68 passes (change 3.2e-13, Sinkhorn residual 9.9e-14, 766 s). The old
  pack (manifest sha256 3bd495a1...) is in the Trash; the new manifest is 3c7895d1....

Goldens re-blessed:

- `tests/golden/p2-pack.txt`: every econ table (rebuilt), `econ_home_shares.arrow` (new to the
  installed pack, ADR 0092) and every calibration table. `p1-pack.txt` and `p1-geo.txt` do not
  move: they are main's whole-province values since the merge.

### BEHAVIOUR: border friction per good in theta class 3 (ADR 0276, proposed)

- P05 is one value per good (`TradeParams::border_nu`, `EconInputs::border_nu`, reference
  `Inputs::border_nu`). `ceteris calibrate --pack` fits it over friction groups
  (`border::friction_groups`): the theta classes, with class 3 split into good 1 (crude oil, gas
  and refined fuels) and good 2 (coal and other mining), each clamped at nu 0 where its ICIO
  target is above its share there (ADR 0092's rule). On the rebuilt pack the class value 0.0524,
  set by crude oil, took coal and mining below its own share and the calibration failed.
- Export format 15 (`params.json` `border_nu` per good), calibration format 10 (`econ_calib.arrow`
  metadata `border_nu` per good): exports and calibration tables of earlier formats are refused.

Goldens re-blessed:

- `tests/golden/p2-fixture/`: export format 15 in every table, `border_nu` of ten values and a
  new static digest in `params.json`, `reference/solution.json` and the calibration (format 10);
  every column of every table is bit for bit the same (`ceteris pack compare` against 0e25521).
  The fixture keeps 0.3 for every good, so no price, quantity or money moves.
- `tests/golden/p2-econ.txt`: every hash (the static digest carries ten border frictions, not
  four). The hashes are the same at 1, 3 and all threads. p0-toy.txt and the core goldens do not
  move.

### Changed: B7 review round on competitive storage (ADRs 0091, 0267)

- The block map takes a stored cell's revenue from its buyers' orders (o / r, the merge read
  R (x + q + e), r times too large) and carries its stock and expectation as states (trade
  SPEC, Block gain). The calibration builds it at the export's storage parameters, and the
  structural digest now carries P56's money cost, P144, P145 and P146 beside P56's delta, so a
  run under storage parameters other than its calibration's is refused. A storage loss without
  speculation is refused (`TradeParams::check_storage`).
- With storage off (the default) nothing moves: the fixture's limits, its calibration and every
  golden hash are unchanged.
- The storage loop's toy test moved to `ceteris-calibrate/tests/storage_loop.rs` and runs on
  `stability::storage_matrix`; the conservation test asserts the spoilage tally and the release
  floor exactly.

### Changed: V1's horizon is 6,000 ticks where competitive storage is on (ADR 0091)

- `v1_fixture_frictionless_matches_reference` runs 6,000 ticks when any good stores, 1,200
  otherwise (owner, 2026-10-31): from the data state the stored goods converge slowly and not
  monotonically (flows 1.5% off at 3,600 ticks, 2.1% at 4,800, 1.4e-4 at 6,000). Storage is off by
  default, so the test and every golden are unchanged.

### Changed: B7 competitive storage (ADR 0091) merged into pre-P3 B, calibration format 9

- Merges claude/storage-bounds (edc2e8d, ee79611, ae1473d: B7 with g_s 0.006). Both sides had bumped the calibration
  format to 8 (ADR 0267's limit gains here, competitive storage there); the merged tables are
  format 9 (`ceteris_calibrate::steady::FORMAT`, `ceteris_econ::calibration::FORMAT`): format-8
  tables of either branch must be recalibrated.
- ADR 0267's country map (wage, local cells, households, pool) carries ADR 0091's storage
  response r_g on a stored good's own demand term, its cross terms and its routes' order shares,
  and on the per-market J (`MarketElasticity::j`); the pool's revenue is sales value, p Q / (1 +
  delta s) at a stored origin; the limit gains are computed at the inputs'
  P56 loss with P144 and P145 at their defaults. B7's guard that dropped the block scale at
  storage parameters off the defaults is gone with the scale: a run with storage on keeps the
  calibration's limit, as at other settings off the defaults (trade SPEC, Block gain).
- Storage stays off by default (`TradeParams::default`: psi and delta 0).

Goldens regenerated (`ceteris calibrate --inputs tests/golden/p2-fixture`):

- `tests/golden/p2-fixture/calibration/`: format 9 in every table's metadata, B7's static digest
  in `econ_calib` (with g_s 0.006), the block limit columns of ADR 0267; every column is bit for bit the
  pre-merge `pre-p3/econ-review` tables (`ceteris pack compare`), and against B7's (ae1473d) only the
  block columns differ (scales there, limits here). p2-econ.txt is B7's (ae1473d); p0-toy.txt and the core
  goldens do not move.

### BEHAVIOUR: storage expectation gain g_s 0.006 (P146, ADR 0091)

- `TradeParams::storage_gain` 0.08 to 0.006, P45's start (Milani 2007; owner approval
  2026-10-31): at 0.08 agriculture's storage loop leaves the stability region, at 0.006 the
  approved values pass the fixture's perturbation test. Storage stays off by default, so no
  price, quantity or money moves.
- ADR 0091's Tests amended (owner, 2026-10-31): `storage_smooths_a_short_cut_below_flow_clearing`
  and `cut_draws_the_stock_to_a_pipeline_floor` replace the ignored
  `stock_hits_zero_only_on_the_cut_side`; the storage loop's toy-market points are re-chosen for
  g_s 0.006.

Goldens re-blessed:

- `tests/golden/p2-fixture/params.json`, `calibration/econ_calib.arrow`,
  `reference/solution.json`: the static digest and `storage_gain` only; every column is bit for
  bit the same (`ceteris pack compare`).
- `tests/golden/p2-econ.txt`: every hash (static digest).

### Added: competitive storage for storable goods, off by default (ADR 0091)

- `Markets::store` at T3: the origins of goods 0, 1, 2, 5 lose delta S of their stock (destroyed,
  tallied) and the merchants order b = max(delta S + psi D x, -(1 - delta) S), x the expected
  return of holding with a convenience yield in cover; the price step reads D + b with kappa2 off
  there, and each such market keeps an expectation pi^e_og (gain g_s). Spoilage replacement in
  the calibration (stage 1 profits, stage 2 sales targets, stage 5 stocks at s D) and the GE
  reference; J and the block map carry the storage order's response. Parameters P56 (delta, k),
  P144 (psi), P145 (zeta), P146 (g_s) in DESIGN 17.
- Off by default (owner ruling 2026-10-31): psi and delta default to 0, since at the approved
  values (`TradeParams::with_storage`) the fixture's default mode grows by 1.0069 a tick from a
  perturbed steady state and frictionless V1 fails. With storage off every price and quantity is
  as before; the storage tests run with it on.
- `Markets` carries `expectation` and `storage` in the snapshot; export format 14
  (`goods.storage_loss`, the storage parameters in `params.json`); calibration format 8 (every
  calibrated pack is recalibrated). `ceteris calibrate stability --storage` prints the storage
  loop's kappa1 limits at the approved values.

### BEHAVIOUR: golden hashes move with the snapshot layout and the static digest (ADR 0091)

- No price, quantity or money moves (storage is off by default); the state hash covers the two
  new market vectors and the static digest the five storage parameters.

Goldens re-blessed:

- `tests/golden/p2-fixture/`: export format 14, `goods.storage_loss` (0), the storage parameters
  in `params.json`, a new static digest; every other value is bit for bit the same.
- `tests/golden/p2-fixture/calibration/` and `reference/`: calibration format 8 and the new
  static digest; every column is bit for bit the same (`ceteris pack compare` against 7ca3a2b).
- `tests/golden/p2-econ.txt`: every hash (snapshot layout and static digest).

### BEHAVIOUR: crude oil and gas from rents produce with the world extraction column (ADR 0270)

- `world_oil_gas_column` sums the ICIO extraction industries (B06, B09) only, which
  `aggregate` now keeps per economy (`CountryIo::extraction`, `extraction_output`). With
  refining in good 1 (ADR 0092) the good-1 column has a_VA 0.418 on 2000 data; extraction has
  0.666, as before refining moved. WDI rents measure extraction, so the merged column gave rent
  economies 1.59 times the gross output and 5 times the own use of good 1.
- `econ_io` moves for the non-ICIO economies with a rent, and so do the calibration and the
  `p2-pack` goldens (to re-bless with the B8 rebuild); the fixture goldens do not move.

### BEHAVIOUR: the block cap linearizes each country's tick and caps at its limit gain (ADR 0267, block review)

- The block map now carries the wage (frictionless clearing, the wage rule at the gains of a
  rise and a cut), local markets and their draws, the households' PIGL and CES demand on this
  tick's wages and last tick's dividends, the profit pool and the move of each slot's months in
  transit with the origins' shares (`ceteris_calibrate::block`): a block is a country, local
  cells included. On the fixture a coupled block beyond its limit grows in `EconWorld` at the
  map's radius to within 2e-3 (`block_map_growth_matches_the_tick`); the first build's map read
  it 0.05 too unstable.
- The calibration stores each capped block's limit gain, b kappa_cell / m (infinite elsewhere),
  in `block_limit_default` and `block_limit_frictionless` (calibration format 8: format-7 tables
  must be recalibrated), and a run caps each cell at min(kappa1, 2 m / J, m L)
  (`MarketElasticity::price_gain`). The cap is continuous in kappa1, P03d and eta: the first
  build dropped it at any setting off the defaults (kappa1 0.0500000001 ran uncapped).
- The calibration checks each capped block stable at its own gains and stops otherwise; the
  stability tolerance 2e-3 is registered (P157).
- Behaviour moves only in capped blocks of calibrated packs; the steady state does not move. On
  the k263 scratch pack (format 8) 11 of 233 blocks are capped in the default mode (Sudan
  0.244, Lesotho 0.333) and 41 frictionless (Sudan 0.341, Albania 0.706, France 0.721). Default
  mode, seed 20: Sudan 2.06 to 1.3e-2 (the first build took it from 1.17 to 2.16). Regression
  against the first build: frictionless Sudan at seed 20 stays far off, 10.75 to 8.37 (0.34
  under the first build's cap of traded cells only). The pack steady-state test now fails on
  the wage's boundedness (Pitcairn, 0.10 of its tolerance, 2.35 times its early drift), no
  longer on the world price index.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: calibration format 8, the block columns renamed to the
  limit gains (all infinite on the fixture, which caps no block); every other column is bit for
  bit the same (`ceteris pack compare` against the format-7 tables). p2-econ.txt, p0-toy.txt
  and the core goldens do not move.

### Changed: the dispatch-mass tolerance carries the rounding below the normal range (owner ruling on x10, ADR 0090)

- A product below 2^-1022 rounds by up to 2^-1074 absolute, and the route factors after it scale
  that error into the units, so dispatched units and sales could differ by far more than 1e-12
  of either at normal flows (x10 border run: 1.3e-9 at sales of 1.5e-297, from a fill times an
  origin weight of 2.8e-310; the reach rescale was 0 throughout). `source` and `dispatch` now
  carry a bound on that rounding (`Sourced::orders_rounding`, `Sourced::shipped_rounding`), and
  `end_tick` allows 1e-12 of the larger plus that bound plus 2^-1022 (trade SPEC, Invariants).
- No hash moves: the bound is scratch and only widens the check. The x10 run now stops at tick 61
  on a payment that does not fit the ledger (block scratch pack), beyond P2's range (ADR 0090).

### BEHAVIOUR: main's whole first-level provinces (ADR 0251) merged into pre-P3 B

- Merges main 2d41a65 (ADR 0251; 27 files, geo only, since main 6fe4c2f). The geo layer is
  main's: 4,594 whole first-level provinces (4,796 split), so every province index moves. The
  econ layer is this branch's: gateway masses (ADR 0092), refined fuels in good 1, calibration
  format 7 with the block scales (ADR 0267).
- Neither side's pack is valid for the merge: main's pack has no gateway mass and calibration
  format 3, this branch's scratch pack (k263) has the split provinces. The merged pack is rebuilt
  and recalibrated at B8 (pre-P3 PLAN, B8 Step 2a); until then every pack-dependent test skips
  or reads a stale pack, and the numbers below that need the pack are not yet measured.
- `crates/ceteris-pack/tests/econ_build.rs` pins main's gateway kinds (286 port, 171 airport,
  143 land crossing) and value-added count (4,368) with this branch's imputed share 0.0754. The
  share is predicted from this branch's change on the split pack (0.0759 to 0.0754), not
  measured on the merged pack.
- Figures this branch measured on the split pack are stale after the merge: ADR 0267's scaled
  blocks (54 of 233 frictionless, 12 default; Albania 0.636, Sudan 0.324, Lesotho 0.348) and
  the Sudan provinces 3464 and 3474; the 4,555 provinces with value added and H2 -0.753 in
  earlier entries. B8 re-measures them.
- Goldens not re-blessed here: `tests/golden/p1-pack.txt` and `p2-pack.txt` carry main's
  hashes, built without this branch's pack changes, and are re-blessed at B8. `p0-toy.txt`,
  `p2-econ.txt`, `p2-as-built-rule.txt` and `tests/golden/p2-fixture` do not read the pack and
  do not move (core and econ golden tests pass).

### Changed: the pack's steady-state money tolerance scales with income (P156)

- `p2_steady_state.rs`: pop income and money hold to max(4 minor units, 2e-6 y_k) on the full
  pack, y_k the pop's steady monthly income (was 2e-6 of the quantity itself; owner approval
  2026-10-30T23:19Z, DESIGN 17 P156). The fixture keeps 1e-9 relative. On the k263 scratch pack
  (format 7) pop money reads 0.511 of its tolerance (1.130 under the old rule); pop income 0.734
  under both.

### BEHAVIOUR: price gain capped per coupled block of commodity markets (ADR 0267)

- Each country's traded cells are linearized together at the calibrated steady state: cross-price
  substitution between its origins of a good, input orders of its enterprises through the
  order-up-to position, and their output's answer to last tick's input prices. A connected
  block whose map is unstable at gains kappa_cell / m (m = P03d) is scaled by the largest b on a
  2^-12 grid that makes it stable there; kappa1_cell = b kappa1 min(1, J_ref / J_cell)
  (`ceteris_calibrate::block`, `world::price_gains`, `MarketElasticity::block_scale`).
- b is computed at the default kappa1 and m for the default mode and frictionless and written to
  `econ_calib_cells.arrow` (`block_scale_default`, `block_scale_frictionless`); calibration
  format 7, so format-6 tables (every calibrated pack, `data/packs/2000` included) must be
  recalibrated. It loads into `EconInputs::market_elasticity` (inputs digest). A run at another
  eta, kappa1 or m keeps the per-market cap alone.
- Behaviour moves only in scaled blocks of calibrated packs. The steady state does not move. On
  the k263 scratch pack 54 of 233 blocks are scaled frictionless (Albania 0.636) and 12 in the
  default mode (Sudan 0.324, Lesotho 0.348); the calibrated fixture scales none.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: calibration format 7 and the two new columns (all 1 on
  the fixture); every existing column is bit for bit the same (`ceteris pack compare` against the
  format-6 tables).
- `tests/golden/p2-econ.txt`, `p0-toy.txt` and the core goldens do not move (the fixture runs from
  its data state, without a calibration, and the calibrated fixture scales no block).
  `p2-pack.txt` waits for the pack recalibration (pre-P3 B8).

### Changed: a user's stock is a floor under the local fill (ADR 0093, amendment of 2026-10-30)

- Defect fix of the as-built chain rule: each user's output was cap min_k F_k, the common fill
  applied even to users whose own stock covers their need, against the split's own rule (the
  stock covers the remainder). Now Y = cap min_k G_k(F_k), G = s + (1 - s) F with s the share of
  the user's need at capacity its stock covers: F is the share of each user's uncovered need that
  the good's output serves. A user fully covered by its stock is not cut, and with no output of
  the good a user runs on its stock. A user without stock is as before, bit for bit.
- Each user's uncovered need is computed from its levels, not as coef Y - b, which cancels to the
  rounding of b where a user runs mostly on its stock (133 of 100,000 stocked random provinces
  stalled that way). The split draws it.
- No golden moves: the chain never binds on the fixture's golden runs, and the steady state never
  rations. Outputs move wherever a stocked user of a short local good was cut below its stock
  (pack: an Algerian enterprise with 2.2 months of every local input in stock produced nothing).
- Each user's floor of each local good is computed once, when the province is built
  (`Province::new`, `Province::from_parts`), not in the chain's inner loops: on 100,000 random
  provinces `local::fills` takes 0.43 us per province with stocks (0.80 before) and 0.37 without
  (0.42), the passes the same. A province whose `cap`, `coef` or `stock` changes after it is
  built is rebuilt (`Province::rebuilt`).
- Fill tests: the translated collapses take producers' floors for the constant stock thresholds
  gave (`translate`, `translated_original`, `translatable`), with the sample and full run
  re-measured; pinned seeds that the floor changes are re-measured or replaced, each with its
  reason; `translated_collapse_stop_refuses_an_off_piece_fixed_point` is removed (no province
  under the floor reaches that case) and replaced by a hand-built regression
  (`local::tests::the_stop_refuses_a_fixed_point_past_a_cover_point`); the stop's result on a
  line of fixed points of gain exactly 1 is pinned and the SPEC records that the fills are not
  unique there (`neutral_good_stop_takes_a_fixed_point_on_its_line`).

### Fixed: the write-off's country total is i128 (ADR 0106)

- `systems::write_off` narrowed the country total to i64 and panicked where the pops' money and
  the excesses passed it (the scratch pack's x10 border run, Taiwan, tick 49). The total moves
  through the wide pool account and stays i128, as does the largest-remainder total (exact long
  division, `mul_div`); each part stays within its weight. No hash moves.

### BEHAVIOUR: inputs ordered by effective demand; the own good caps labour too (ADR 0266)

- E3 orders a traded input whose cap cut the enterprise's labour at E1 on notional output,
  VA(L_notional) / a_VA, and every other input on constrained output, VA(L) / a_VA at this tick's
  employment (Benassy 1975, 1982; Dreze 1975; owner decision 2026-10-30T22:43Z). E1 hands E3 the
  binding inputs (`systems::scarcest_inputs`, `Scratch::short`) and the employment it would
  allocate without the cap (`Scratch::notional`).
- The labour cap counts every traded input, the enterprise's own good included (owner decision
  2026-10-30T22:43Z); the own-good exclusion of the first build covered a lock that came from E3
  planning orders on the output the cap had cut.
- Why the hashes move: in the fixture's default run caps bind from tick 1 as stocks run short, and
  the short inputs are now reordered on notional output; the P2 fixture golden differs from tick
  12. Where no cap binds nothing changes: the fixture's calibrated state and the scratch pack's
  steady start are bit for bit as before (pack: through tick 72, where the first cap binds).
- Stress (ADR 0266, As built): frictionless sweep seeds 0 to 9 no panic (one before), structured
  perturbations 8 and 2 overflows of 24 (11 and 10 before), the spiral case at index 1.55 (2.7).
  `input_orders_plan_on_capacity_output` is now `input_orders_plan_on_notional_output_for_the_short_input`;
  `frictionless_unemployment_is_the_natural_rate` also allows province 20 at ticks 8 and 9 and
  checks the wage where caps leave more than u* unemployed.

### BEHAVIOUR: labour capped at what traded inputs allow (ADR 0266)

- E1 caps each labour target at the labour whose output the enterprise's traded input stocks
  after T1 allow, its own good left out (included since: entry above) (`systems::input_output`,
  `production::labour_for_value_added`). Local inputs set no cap: the same-tick chain bounds
  them, and both bounds from last tick's chain failed (owner decision 2026-10-30; ADR 0266). Both wage rules read the capped targets. Frictionless, the wage
  clears on them; where no cap binds at the uncapped root that root is kept bit for bit, and
  where every enterprise that would hire is at its cap (flat demand) the wage is min(last wage,
  lowest marginal value product at the caps) (owner decision 2026-10-30).
- Why the hashes move: the fixture's data state holds one month of base inputs, so the caps sit
  at L0 from tick 0 and bind wherever stocks run short; the P2 fixture golden differs from tick
  12. Steady starts do not move until a cap binds (scratch pack: see ADR 0266, As built).
- The frictionless ledger overflow is gone: `frictionless_labour_spiral_overflows_the_ledger`
  is now `frictionless_labour_spiral_is_bounded`, and a seeded 40-draw frictionless price sweep
  is added. `frictionless_unemployment_is_the_natural_rate` allows more unemployment where caps
  bind (province 24, tick 1).

### Added: benchmark harness with welfare and ACR in Rust (ADRs 0200, 0207)

- `ceteris_calibrate::shock` parses shock files (countries by ISO3 code) and applies tariff,
  iceberg (ntb, border) and productivity shocks; iceberg shocks fold the bulk legs into route
  taus, so the kernel is the default one but for the shocked crossings.
  `ceteris_calibrate::benchmark` runs a calibrated pack frictionless from its steady state and
  computes welfare, the multi-sector ACR value and the foreign share.
- The comparative-statics example of 28 October (90a6940) moves to
  `crates/ceteris-calibrate/examples/shock.rs` as a wrapper over both, with its four CSVs.
- Benchmark shock files in `crates/ceteris-calibrate/tests/data/benchmark/`. No behaviour moves.
- `benchmark::acr_io`: the ACR prediction with input-output linkages, -Omega' (I - A')^-1
  diag(1/theta) d ln lambda (Costinot and Rodriguez-Clare 2014; Caliendo and Parro 2015), A the
  country's cost shares; ADR 0265 (proposed) makes it ADR 0207's ACR criterion, which C7
  asserts at B8. `acr` and `acr_io` give NaN, not +inf, where a home share vanishes in
  one run only. Hard Brexit adds a tariff only up to the EU common external tariff (CYP, HRV,
  MLT and ROU already met it with GBR in 2000). `EconInputs::fold_bulk_into_route_taus` is the
  one fold of the bulk legs, used by the shocks and `fixture::unreachable_island`.

### BEHAVIOUR: per-market price gain, capped at half each market's stability limit (ADR 0263)

- T4 moves each market by kappa1_cell = kappa1 min(1, J_ref / J_cell), J_ref = 2 m / kappa1 with
  the new P03d m = 0.5 (`TradeParams::gain_share`, `TradeParams::price_gain`) and J_cell = E +
  eta eps / (2 - eta) at the run's eta. `Markets::reprice` takes the gain per cell;
  `Layout::price_gain` holds it, computed once in `EconWorld::new` (`world::price_gains`).
- The calibration computes E (own-price elasticity of the cell's orders, Leontief buyers at
  Gamma P_d) and eps (the largest supply elasticity of the cell's enterprises; ADR 0263 amended
  from the output-weighted mean as built) at the calibrated point
  (`ceteris_calibrate::elasticity`) and writes them to `econ_calib_cells.arrow`
  (`demand_elasticity`, `supply_elasticity`); calibration format 6, so format-5 tables (every
  calibrated pack, `data/packs/2000` included) must be recalibrated. They load into
  `EconInputs::market_elasticity` (inputs digest); P03d joins the static digest only for inputs
  that carry them. Inputs without a calibration run kappa1 in every market.
- Behaviour moves only where a market's J exceeds 20: frictionless runs of a calibrated pack
  (the 0256 pack: 298 traded cells), and in the default mode wherever a cell's J exceeds 20.
  The study found none on main's 0256 pack (J at most 16.9), and the fixture has none (12.5;
  frictionless 13.8, so no fixture run moves). That is not established for the rebuilt pack:
  this branch's scratch pack (pre-0256) caps 383 traded cells in the default mode, J up to 32.4
  at Lesotho g1 (eps 84.81 at a_VA 0.021309, from Senegal's donor good-1 column, which 14
  economies share: BEN CAF COM GIN GMB GNB LSO MDG SDN SEN TGO TZA ZMB ZWE), and ADR 0256
  replaces that column only for economies with a rent. Pending B8, which lists the
  default-capped cells on the rebuilt pack, and an owner ruling if any remain (ADR 0263, As
  built).
- A traded cell that reaches no buyer with spending gets E = 1 + theta (Pi 0), as in the study.
- A data-state start of calibrated inputs under structural parameters other than the
  calibration's is refused (`EconWorld::new`), as a steady start is, since its gains would be
  stale. `EconWorld::set_network` keeps the calibrated gains.
- `params.json` of an export gains `gain_share` (P03d).
- `conservation_over_120_ticks`'s frictionless case that overflows the ledger is now the ignored
  test `frictionless_labour_spiral_overflows_the_ledger` (known defect: E1 hires labour it cannot
  equip; owner decision pending), so the property test is green.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: calibration format 6 and the two new columns; every
  existing column is bit for bit the same (`ceteris pack compare` against the format-5 tables).
- `tests/golden/p2-fixture/params.json`: `gain_share` 0.5 under P03d; the static digest does not
  move. The fixture's other export tables and its reference do not move.
- `tests/golden/p2-econ.txt`, `p0-toy.txt` and the core goldens do not move (the fixture runs
  from its data state, without a calibration). `p2-pack.txt` waits for the pack recalibration
  (pre-P3 B8).

### Changed: H2 distance reported, H2 per class on the model's kernel (ADR 0264)

- `p2_gate.rs::h2_distance_elasticity` prints the distance coefficient against -1.1 to -0.7 and
  fails only on a non-finite or non-negative one (owner ruling A, 2026-10-30).
- `h2_theta_by_class` controls for the model's country-pair kernel net of tariffs
  (`model::ln_country_kernel`, sourcing weights) and gates theta_c within max(2 pair-clustered
  s.e., 1% of theta_c); the ln distance version is printed. New `ppml::class_tariff_fit`.
- No golden moves.

### BEHAVIOUR: bulk freight rate on for theta class 3 by default (ADR 0247, owner ruling 2026-10-30)

- P154 0.026 and P155 0.40 for class 3 (goods 1 and 2), 1 for classes 0 to 2, in
  `TradeParams::default`. ADR 0247's criterion 3 was ill-posed (H2 distance was outside its band
  before the rate, -0.509 off, -0.463 on); criteria 1 and 2 pass. Class 3 now has a border
  friction root on the pack (nu 0.0078 on the B2 scratch pack), so ADR 0092's clamp no longer
  applies to it.
- The fixture builds its own bulk legs: its six sea crossings at P154 times its sea cost per
  tonne-km (it has no ports, so P155 scales nothing); every other leg is unchanged.
  `TradeParams::bulk_off` gives the rate off, for networks without bulk legs: hand-built test
  networks, the autarky world and `fixture::unreachable_island` (route taus exclude bulk legs,
  so it folds class 3's bulk legs into its route taus: its kernel is the default fixture's but
  for the cut).

Goldens re-blessed:

- `tests/golden/p2-fixture/`: only class 3 moves. `legs` gains the bulk costs and hours (NaN
  before), `kernel_crossing` changes for goods 1 and 2 only (k up to 2.6e4 times for coal on
  the sea lanes, inv_loss by up to 82%), in `provinces` `base_price_1` and `base_price_2`
  fall by up to 12% and 45%, and `gamma_1` and `gamma_2` move by up to 1.9e-4; `params.json`
  sets the class-3 bulk fields, and the static digest changes. Every other value is bit for bit
  the same.
- `tests/golden/p2-fixture/calibration/`: goods 1 and 2 move by up to 1.4% in price and output;
  coal's input coefficient and stock (`coef_2`, `stock_2`) by up to 80%, in units, since its
  delivered price falls by up to 44%; the pipeline by up to 80% (coal). Every other good moves
  by 1e-5 or less, through the general equilibrium.
- `tests/golden/p2-fixture/reference/`: the frictionless GE equilibrium moves with the cheaper
  coal and oil crossings: cross-border coal flows by up to 9.8 times, oil 47%, other goods 2.6%
  or less; prices by up to 1.3%, wages 0.75%.
- `tests/golden/p2-econ.txt`: every hash (the inputs digest carries the fixture's bulk legs).
  `p0-toy.txt`, `p1-geo.txt` and `p1-pack.txt` do not move; `p2-pack.txt` waits for the pack
  rebuild (pre-P3 B8).

### BEHAVIOUR: buyers pay the CES index with selection on trade links (ADR 0200)

- Buyers of a traded good pay q_d = Gamma_d,g P_d, the CES index times a selection constant per
  cell fixed where the world is calibrated (owner ruling 2026-10-30, option A): there q_d is the
  delivered unit price of the physical arrivals, 1 / alpha_d, as before. Every route delivers
  what the buyer paid over q_d, whatever the origin: shipped units melt by the route's physical
  loss and selection adds (or, where the physical cost is below q_d, takes) the rest.
  `Sourced` gains `buyer_price`, `home` (origin units bought at home), `survived` (by arrival
  slot) and the `selected` tally beside `lost`; `source` takes Gamma per province.
- T2b books selection in the ledger: home purchases arrive as delivered units at the buyer,
  and each transit account is brought to the pipeline, creating what selection adds and
  destroying the melt. A new invariant checks every tick that what T2b creates less what it
  destroys is the selection term less the melt.
- `ProvinceData::gamma` (in the inputs digest): the data state's 1 / (alpha_d P_d) at prices 1,
  or the calibration's q_d / P_d at the calibrated prices. Calibration format 5
  (`econ_calib_cells.arrow` gains `gamma`); export format 13 (`provinces` gains `gamma_g`). The
  calibration prices buyers at 1 / alpha_d at every pass (`Model::physical`); the reference
  model prices them at Gamma P_d where its inputs carry Gamma.
- The lead and the calibrated pipeline count arrivals by value over q_d instead of by
  physical units, so the arrival slots of a destination are weighted by what it pays on each
  route.

Goldens re-blessed:

- `tests/golden/p2-fixture/`: `provinces` gains `gamma_0` to `gamma_9`, and `params.json` its
  format and static digest. Every other value of the export, base prices included, is bit for
  bit the same (the other tables change only in their `export_format` metadata).
- `tests/golden/p2-fixture/calibration/`: stage 1's values (output value, value added, sales,
  rebates, prices, coefficients, PIGL weights) are bit for bit the same; the lead moves by up
  to 0.165 months (52% relative in one cell; the sum over cells +0.8%) and the pipeline by up to
  52% in one entry (+1.4% in total units), because arrivals are now split over slots by value;
  `gamma` is new.
- `tests/golden/p2-fixture/reference/`: the frictionless GE equilibrium moves (prices by up to
  2.0%, wages 2.0%, cross-border flows up to 16%): it lies away from the data state, where
  buyers now pay Gamma P_d rather than 1 / alpha_d.
- `tests/golden/p2-econ.txt`: every hash. The inputs digest carries Gamma. The fixture run
  starts at the data state, where its Gamma is fixed, so buyers pay 1 / alpha_d at tick 0; the
  data state is not a steady state, so prices move from tick 1 and q_d then follows P_d rather
  than 1 / alpha_d. Arrivals are also split over slots by value from tick 1.
- `p0-toy.txt`, `p1-geo.txt` and `p1-pack.txt` do not move. `p2-pack.txt` waits for the pack
  rebuild (pre-P3 B8).

### BEHAVIOUR: bulk freight rate per theta class, built and off; class 3 clamped at nu 0 (ADRs 0247, 0092)

- A theta class can be shipped at a bulk freight rate: its legs are least-cost paths on the
  graph repriced with the sea cost per tonne-km times P154 and the listed and minor port fees
  times P155 (`TransportParams::bulk`, `Network::bulk`, built at load where a class is off 1;
  in the inputs digest only when present). The sourced class-3 values are 0.026 and 0.40, from
  2000 tanker and dry-bulk voyage rates (UNCTAD Review of Maritime Transport 2001 and 2002).
- Off by default (1 for every class): ADR 0247's ablation test failed on H2 distance (-0.463
  with the rate on, band -1.1 to -0.7).
- The border friction fit clamps a class at nu = 0 when its ICIO target is above its share at
  nu 0, and reports it (`Fit::clamped`), instead of stopping (ADR 0092, Amendment 2026-10-30);
  on the 2000 pack class 3 is clamped (target 0.2964, share 0.2007).
- Export format 12: `legs` gains `bulk_cost_per_t` and `bulk_hours`, `params.json` gains
  `bulk_sea`, `bulk_port` and `bulk_classes`.

Goldens re-blessed:

- `tests/golden/p2-fixture/`: the export's tables for format 12 (schema metadata, the two new
  leg columns, NaN on the fixture, which has no bulk legs) and `params.json` (the new fields). The
  fixture's kernel, digest, reference solution and calibration do not move.
- `tests/golden/p2-econ.txt`, `p0-toy.txt`, `p1-geo.txt` and `p1-pack.txt` do not move.
  `p2-pack.txt` waits for the pack rebuild (pre-P3 B8).

### BEHAVIOUR: the as-built price rule's hashes re-recorded at 33fd1fa (ADR 0090; 5f26feb)

- `tests/golden/p2-as-built-rule.txt` holds the hashes of the price rule as built just before
  ADR 0090's split rule, which that ADR's special-case test compares against at the mapped
  gains. The model moved since f2f5e5b (theta classes, masses, border friction per class, the
  exact local fill, i128 aggregates, pi^e outside the clip), so all 360 hashes were recorded again
  from the unchanged rule at 33fd1fa. No rule or equation changes; the other goldens do not move.

### BEHAVIOUR: calibration passes mixed in relative units

- The Anderson mixing of the calibration passes holds the rebates and the PIGL scales relative to
  their block's largest magnitude, the units `change` measures them in, instead of in money: its
  least squares weighed the rebates' residual (about 1e7) against the prices' (about 1) and fitted
  the rebates alone. On the full pack with the B1 tables the passes wandered for 100 passes; the
  pass map itself cycles there. No equation or fixed point changes.

Goldens re-blessed:

- `tests/golden/p2-fixture/calibration/`: every table moves by at most 3.0e-12 relative (the
  pipeline units; prices and coefficients by at most 6e-13), and the fixture now settles in 24
  passes instead of 21. The fixed point is the same to the 1e-12 the passes stop at; the
  different path ends at a different point inside that tolerance.
- `tests/golden/p2-econ.txt`, the fixture export and reference, `p0-toy.txt`, `p1-geo.txt`,
  `p1-pack.txt` and `p2-pack.txt` do not move.

### BEHAVIOUR: gateway masses and the border friction per theta class (ADR 0092)

- Every gateway carries a mass, its share of its country's 2000 trade throughput (1/k for a
  country's k gateways: the pack has no throughput per gateway); a crossing a to b weighs
  m_a m_b, so access no longer grows with the number of gateway pairs. `gateways.arrow` gains
  `mass`; a pack without it is refused at load with an error naming the column.
- P05 is one nu per theta class (`TradeParams::border_nu: [f64; 4]`); the default stays 0.3 for
  every class. `ceteris calibrate --pack` fits them to ICIO 2000's cross-border share of each
  class (the new pack table `econ_home_shares.arrow`) before the steady state, records them in
  the calibration (format 4), and a calibrated world runs under them
  (`EconInputs::trade_params`). The fixture keeps the default.
- Export format 11 (`gateways.mass`, the masses in the crossings' k, `border_nu` a list); the
  static digest encodes nu as a list.
- The P2 gate's H2 per class asks that each class's theta_c lie within 2 pair-clustered
  standard errors of its PPML estimate (ADR 0092), in place of the prior bands.
- Calibration's stage 2 scaling may run 100,000 sweeps (was 20,000; a slow mode on the full pack
  at theta 16.91), and an Anderson-extrapolated step that leaves f64 restarts the mixing from the
  plain sweep it extrapolated instead of failing. Neither moves a golden.

Goldens re-blessed:

- `tests/golden/p2-econ.txt`: every hash (the masses change the fixture's crossing factors, and
  nu enters the digest as a list). The hashes are the same at 1, 3 and all threads.
- `tests/golden/p2-fixture/`: the export in every table (format 11), the reference solution and
  the calibration (format 4, `border_nu` in its metadata) at the mass-weighted kernel.
- `tests/golden/p0-toy.txt`, `p1-geo.txt` and `p1-pack.txt` do not move. `p2-pack.txt` waits for
  the pack rebuild (pre-P3 B8): the installed pack has neither the mass column nor the home
  shares.

### BEHAVIOUR: PIGL inverted jointly over each country's pops at within-pop dispersion (ADR 0094)

- Every pop spends at its country's within-pop log income dispersion s_w, s_w^2 = max(0, s_nat^2 -
  Var_k ln m_k) over the pops' base incomes per person, instead of the national Gini's s_nat.
- The PIGL weights are inverted per country jointly over its pops, each at its own buyer prices
  and income, so that their spending-weighted shares are the 2000 final demand shares exactly:
  at prices 1 and the base incomes at load, at the province buyer prices of each pass in
  calibration stage 4 (which no longer inverts at country unit-value prices).
- The weights carry s_w: `pigl_sigma` in `econ_calib_countries.arrow`, and in the inputs digest.
  The calibration summary lists the countries with s_w = 0 (`within_sigma_zero`).
- The calibration passes stop at a relative change of 1e-12 (`PASS_TOL`, was 1e-11), so the
  returned state is a fixed point to the 1e-12 its checks claim; the fixture now takes 21 passes
  (20 before this change).

Goldens re-blessed:

- `tests/golden/p2-econ.txt`: every hash (the weights and s_w). The hashes are the same at 1, 3
  and all threads.
- `tests/golden/p2-fixture/`: `pigl_check.arrow`, the calibration (the PIGL weights, `pigl_sigma`,
  the state at the new household shares, 21 passes at the new pass tolerance) and the reference
  solution.
- `tests/golden/p0-toy.txt`, `p1-geo.txt`, `p1-pack.txt` and `p2-pack.txt` do not move.

### Changed: one exact fill per local good (ADR 0093)

- The same-tick chain gives each local good one fill, the limit of the fill iteration from 1,
  solved exactly with the work bounded (ADR 0093, amendments of 2026-10-29); the 32-pass bound and
  the clearing of what it left short are gone. It changes outputs wherever the chain binds. No
  golden moves: the fixture's default and frictionless runs never bind it.
- Rules that can change outputs where the chain binds:
  - No fall below rounding (4,096 eps f per cycle) is extrapolated.
  - A pass at what f64 resolves settles at a confirmed fixed point of the last passes, or stops
    with every good fitting to 1e-12 of its flows (the Leontief tolerance).
  - After 256 passes, the fills move to the last pass's fixed point, clamped to [0, f], or the
    stall is reported (`Scratch::chain_stalled`).
  - A call ends at 1,024 passes (`local::PASS_CAP`) on a counted fallback: the fills as they
    stand where every good fits to 1e-12 of its flows, else the goods that do not set to 0.
  - Markets balanced exactly at the limit keep their fills; before, the doubling took them to 0.

### BEHAVIOUR: refined fuels in good 1, four harmonic theta classes, theta scale (ADRs 0092, 0101, 0023)

- ICIO C19 (refined petroleum) and its HS lines move from good 5 into good 1, renamed "Crude oil,
  gas and refined fuels"; good 5 is renamed "Chemicals and metals". `read::icio::icio_good` now
  reads `goods::icio_industry`, so the pack has one industry map.
- Class theta is the trade-weighted harmonic mean over HS lines, on the Caliendo-Parro
  replication vector (Auto and Other Transport 8.22; owner ruling, ADR 0023 amendment). The rule
  draws four classes: 2.91 (food; chemicals and metals), 4.14 (machinery, electronics and
  vehicles), 7.68 (agriculture; light manufacturing) and 16.91 (crude oil, gas and refined fuels;
  coal and other mining). `TradeParams::default()`, `gravity::CLASSES` and `THETA_DEFAULT` follow;
  the P01 prior is 2.91 to 16.91.
- `TradeParams.theta_scale` (P150, default 1) multiplies every theta where the kernel is built. It
  enters the static and structural digests and `params.json` (export format 10), and the reference
  applies it to the exported theta.
- The transit invariant allows 1e-12 of the good's market turnover beside its 1e-9 relative
  tolerance: markets fill the transit account by differences of their holdings, and tiny shipments
  vanish against large stocks.
- `econ_goods.arrow` records each good's class with the class's harmonic and arithmetic theta.
  The installed 2000 pack is not rebuilt here: its econ tables and calibration still have refined
  petroleum in good 5 and the old classes until the pack is rebuilt and recalibrated.
- Side effects of the move (ADR 0092, As built): refined fuels take the primary tariff group
  (group 0, with good 1); good 5 stays storable (P151) without refined fuels; good 1's P02
  coverage stays 1 month; PIGL category M is unchanged for goods 1 and 5.

Goldens re-blessed:

- `tests/golden/p2-econ.txt`: every hash (the new thetas and P150 in the static digest). The
  hashes are the same at 1, 3 and all threads.
- `tests/golden/p2-fixture/`: every table (export format 10), `params.json` (thetas, classes,
  P150), the reference solution and the calibration, all at the new thetas.
- `tests/golden/p0-toy.txt`, `p1-geo.txt`, `p1-pack.txt` and `p2-pack.txt` do not move.

### BEHAVIOUR: i128 aggregate accounts, pi^e outside the clip, calibrated nominal level (ADR 0106)

- The snapshot codec moves to format version 2: the ledger writes each account's kind and its
  balance as `i64` (pops, enterprises, transit) or `i128` (markets, gateways, rebate and profit
  pools, the mint). A snapshot of format 1 is a `DecodeError` naming its version.
- The price and wage rules clip the gap terms only; expected inflation passes through. Storable
  commodities (goods 0, 1, 2, 5) clip at 0.3 (P151, `TradeParams::c_max_storable`), carried in
  the snapshot header beside P148, outside the static digest, and listed in `params.json`.
- Calibration rescales the traded r each pass so world traded value added equals the data's;
  the passes alone fixed the r only up to one common factor, which depended on the start. The
  fixture's calibrated nominal values (VA0, output, w0, money, pipeline, rebates) move by 1.9%
  and its PIGL scales by 1.4% (the factor to the power eps); a recalibration of the 2000 pack
  moves them by 2.56% (r from 0.98795 to 1.01322 for agriculture). The installed pack tables are
  unchanged and still load until the next recalibration of the pack.

Goldens re-blessed:

- `tests/golden/p0-toy.txt`, `tests/golden/p2-econ.txt`: every hash (format 2 and the account
  kinds in the canonical bytes; where the clip binds and pi^e != 0 the step is pi^e larger,
  elsewhere the sum rounds differently). The hashes are
  the same at 1, 3 and all (14) threads.
- `tests/golden/p2-fixture/params.json` (P151) and `tests/golden/p2-fixture/calibration` (the
  nominal level). The fixture reference is unchanged.
- `tests/golden/p1-geo.txt`, `p1-pack.txt` and `p2-pack.txt` do not move.

### BEHAVIOUR: provinces are whole first-level regions (ADR 0251)

- `data/packs/2000` is rebuilt without the 250,000 km² split: 4,594 provinces (from 4,796; the
  295 pieces of 93 regions are whole again), largest 3,053,172 km² (from 402,129). Counties
  (53,084, 357 unassigned), cells (78,483), sea zones (725), ports (1,001), airports (1,154) are
  unchanged; nodes 40,187 (40,534), edges 133,907 (134,810), minor ports 1,233 (1,283), coastal
  provinces 1,864 (1,934), county area outside its province 0.0274 (0.0302). Gateways stay 600
  (286 port, 171 airport, 143 land crossing; were 287, 168, 145); provinces with value added
  4,368 (4,555); `va_imputed_share` 0.0759.
- Recalibrated by `ceteris calibrate --pack` with ADRs 0256 and 0263 (41 passes, Sinkhorn
  residual 8.3e-14).
- Every province index moves, so every province-indexed table, the calibration tables and the
  least-cost trees move. `crates/ceteris-pack/tests/data/pixel_cells.txt` maps each old index to
  the whole province's new index; the build stats pinned in `tests/econ_build.rs` follow the
  new gateway kinds, value-added count and imputed share.
- P2 gate on the new pack: H2 distance -0.745 (s.e. 0.015, pseudo-R2 0.982, 47,306 pairs)
  passes; H2 per class passes (food 1.662, s.e. 0.176; machinery 3.502, 0.525; the five-good
  class 9.173, 0.323). 100 years: no violation, world price index 1.000000000000006. 1 vs 8
  threads, 120 ticks: identical hashes. V1 from the data state stays open (price 0.907, wage
  0.749).
- V1 from the perturbed steady state FAILS on flows: seed 20 price 9.27e-3, wage 4.10e-3, flow
  units 2.71e-2, value 2.53e-2 (Albania to Italy, coal and other mining); seed 21 8.34e-3,
  2.62e-3, 2.02e-2, 1.87e-2; seed 22 1.157e-2 (ALB-1524), 4.23e-3, 3.78e-2, 3.73e-2. Sudan
  (SDS-871 Unity, SDN-882 South Kordufan) now converges under every seed. The miss is main's:
  main's split pack, built and calibrated fresh, fails seed 20 in Albania by more (price
  1.047e-2, wage 1.191e-2, flow units 3.10e-2). Albania's pops hold 0.22 ticks of income and
  their money moves 10 to 16% after the perturbation.
- `p2_steady_state::pack_calibrated_state_holds_to_2e_6_and_4_minor_units` FAILS: pop money
  reaches 1.493 times its tolerance at tick 10 (0.729 after tick 60), on Pitcairn's tertiary pop
  (1,700 units, against the floor of 4 minor units); every other series stays within 0.6. Main
  passes it.

Goldens re-blessed:

- `tests/golden/p1-pack.txt`, `tests/golden/p2-pack.txt`: every province-indexed table
  (provinces, cells, counties, nodes, edges, gateways, `econ_provinces`, `econ_pops`), every
  calibration table and the web fills, attributes and tile layers. Against main, `sea_zones`,
  `countries`, `chokepoints`, `econ_goods`, `econ_countries`, `econ_io` and `econ_tariffs` are
  unchanged.
- `tests/golden/p1-geo.txt`: every source, since the network changes; `IND-2447.1` is now
  `IND-2447`.
- `tests/golden/p0-toy.txt` and `tests/golden/p2-econ.txt` do not read the pack and are
  unchanged.

### BEHAVIOUR: world technology for crude oil and gas set by rents (ADR 0256)

- Outside ICIO, crude oil and gas VA set from WDI rents now produces with the ICIO world input
  column (output-weighted) instead of the donor's, which could have next to no such sector
  (Sudan took Senegal's a_VA of 0.072). `econ_io` and the calibration move; `tests/golden/p2-pack.txt` is re-blessed from the owner-side build.

### BEHAVIOUR: partial WDI sector shares and oil and gas from rents (ADR 0249)

- Outside ICIO, a missing agriculture, industry or services share no longer drops its VA: the
  goods it covers take GDP times the ICIO median VA over GDP less the known shares. Kuwait goes
  from 0.14 to about 35 bn USD (GDP 37.7 bn); BMU, ERI, KEN, LBY, MAC, MDG, PNG and TUV rise to
  the median too.
- Where WDI has oil or gas rents (two new WDI series), crude oil and gas VA is GDP times the
  rents times the ICIO ratio of crude oil and gas VA to rents, out of its group and at most the
  largest ICIO share of oil and gas in industry, instead of the donor's split (LBY, DZA, VEN, KWT had near-zero oil).
- `econ_countries`, `econ_provinces` and the six calibration tables move (40 passes);
  `econ_io` and the other econ tables are unchanged. The manifest's `va_imputed_share` goes from
  0.0743 to 0.0759.
- The P2 gate passes. Moved: enterprises 39883 to 38912; Suez-dependent share of trade in units
  0.0424 to 0.0433 (with the closure 0.0320 to 0.0321), in value with the closure 0.0305 to
  0.0302; world price index with the closure 1.00017 to 1.00004. The V1 fixture deviations and
  the 100-year run's violation counts (all zero) are unchanged.

Goldens re-blessed:

- `tests/golden/p2-pack.txt`: `econ_countries`, `econ_provinces` and the six calibration
  tables.
- `tests/golden/p2-econ.txt` and the other goldens do not read these tables and are unchanged.

### BEHAVIOUR: the 2000 pack and its calibration are built in Rust (ADR 0113, step 4f)

- `data/packs/2000` is regenerated by `ceteris pack build` (GEOS 3.15, h3o centres) and
  recalibrated by `ceteris calibrate --pack`; 25 files are replaced (every table, the manifest,
  both fill files, the tiles archive), `web/provinces.json` and `web/counties.json` are equal
  byte for byte. Schemas, metadata and pack format 3 are unchanged.
- The bytes move because arrow-rs writes other bytes than pyarrow. The values move only where
  ADR 0113 step 3 expects: GEOS 3.15 moves `counties.area_km2` (7.8e-11) and `edges.length_km`
  (1.1e-12), as the Python build on GEOS 3.15 shows against the old pack; h3o's cell centres move
  cell areas (3.5e-11), terrain means (1.1e-10), split provinces' and their counties' areas
  (1.2e-8, 4.8e-8) and sea node positions (2.9e-12). The econ tables are equal (0).
- The kernels move by at most 1.4e-12 (from `edges.length_km`), so the export's static digest
  moves; the calibration tables agree with the old ones within 7.0e-11 (46 passes).
- The P2 gate numbers are unchanged at their printed precision (econ SPEC, P2 gate).

Goldens re-blessed:

- `tests/golden/p1-pack.txt`, `tests/golden/p2-pack.txt`: every digest but the two attribute
  files.
- `tests/golden/p1-geo.txt`: every source, because the edge lengths move in the last bits.
- `tests/golden/p0-toy.txt` and `tests/golden/p2-econ.txt` do not read the pack and are
  unchanged.

### BEHAVIOUR: loss write-off beyond three months of base sales (ADR 0112, Task 20b)

- After E4's distribution, an enterprise's retained loss beyond M = 3 months of its base sales
  (P148; VA0 / a_VA, the calibrated steady-state sales value) is written off against its
  country's pops in proportion to their positive money: no pop goes below zero, a shortfall is
  shared over the enterprises and carried, and both sides are exact i64 largest-remainder splits
  moved through the country's pool account (flow `WRITE_OFF`, not income).
- Province markets keep the signed rule: limited liability with a write-off still inflates the
  fixture's run from the data state (world price index 13 at tick 1,200).
- `EconParams::write_off_months` is new and outside the static digest; the snapshot header carries
  it after the digest (checked by `restore`) and `params.json` lists it with P148, so every state
  hash and the fixture golden move. An infinite value turns the write-off off. The homogeneity
  property test runs with it off, since the cap is nominal.
- Steady states and the pack's default run are unchanged apart from the header: no balance is
  negative there.

### BEHAVIOUR: enterprises have limited liability (owner decision 2026-10-26, Task 20)

- At E4 an enterprise pays its balance into its country's profit pool only when the balance is
  positive. A loss stays on the enterprise's own account as retained losses (a negative balance
  at the clearing facility, no interest), and later cash flow repays it before anything is paid
  out. Enterprises never pay a negative dividend; before, losses were pooled and could reach pops
  as negative dividends.
- `EconWorld::profit` of an enterprise is now its balance before the payout: this tick's cash
  flow less any loss it carries.
- Province markets still pay their signed cash flow. Applying the same rule to them, as ruled,
  makes the fixture's run from the data state inflate without bound (merchants' stock purchases
  stay as retained losses while pops keep the money: world price index 15 at tick 1,200 and 129
  at 2,400). It is held for the owner (Task 20 fix round 1); ADR 0112 records the outcome.
- The calibrated steady state is unchanged (every enterprise earns (1 - s_L) VA0 > 0); the
  fixture golden `tests/golden/p2-econ.txt` moves because enterprises run losses early in the
  run from the data state.

### BEHAVIOUR: runs start from the ADR 0089 calibrated steady state (Task 18e)

- The data state is the steady state. A world whose inputs carry the calibration tables of
  `python -m ceteris.reference calibrate` (`EconInputs::calibrate`; `EconInputs::from_pack` when the
  pack holds them) reads A, VA0, L0, a_VA, the coefficients (both S09 settings), w0 and the PIGL
  weights from them and starts from their steady state: posted prices, the last D, Q and sales,
  merchant and input stocks, the pipeline and pop money. The loader checks `calibration_format` 3
  and the static digest of the uncalibrated inputs. `ceteris export --pack` writes the
  uncalibrated world (`from_pack_data`); `ceteris run --pack` starts calibrated.
- Natural-rate wage wedge: dlnw = clip(pi^e + kappa_w (x + u*), -c_max, c_max), the frictionless
  wage clears (1 - u*) L^s, and the base point and initial employment use u*
  (`econ_countries.u_star`; a generated world takes its 2000 rate). The GE reference clears labour
  at (1 - u*) L^s too.
- National profit ownership (owner, 2026-10-25): at E4 enterprises and province markets pay
  their cash flow into one profit pool per country, paid to its pops by population share. The
  rounding is cumulative shares, half to even, so the split is exact in minor units.
- Export format 8: `countries.u_star`.
- 2000 pack: the calibration tables are installed into `data/packs/2000`, and their sha256 joins
  `tests/golden/p2-pack.txt`.

Goldens re-blessed:

- `tests/golden/p2-econ.txt`: every hash, because of the profit pool accounts, national dividends
  and the wedge.
- `tests/golden/p2-fixture`: format 8, and the reference re-solved at the natural rate under
  national ownership.
- `tests/golden/p2-fixture/calibration`: new.
- `tests/golden/p2-pack.txt`: the six calibration tables' sha256.

Fixed point over 120 ticks with every friction on:

- Fixture: largest relative drift 5.7e-11 (pop money), inside 1e-9.
- Full pack: limited by integer money (1e-4 USD) and carried through each country by national
  dividends and domestic trade (ADR 0089 As built). The test holds:
  - real quantities to 2e-6 relative;
  - money to 2e-6 relative or 4 minor units;
  - world aggregates to 1e-9;
  - bounded drift.
- Full-pack maxima: price 1.9e-7, employment 5.1e-7, pop income 155 minor units (5.2e-9
  relative), world price index 5.4e-15. V1 maxima on the fixture: price 2.3e-6, wage 1.0e-6,
  flow units 5.3e-6, flow value 5.4e-6. Decay per tick is 0.99505 frictionless and 0.99564 in the
  default mode.

### BEHAVIOUR: trade elasticities follow the OECD key (ADR 0023 amendment)

`TradeParams::default()` moves from the classes of the WITS and UNSD route to those the ADR 0023 rule
draws from the OECD BTiGE key with the gold and books adaptations (owner decision, 2026-10-25):

| Good | theta before | theta now |
|---|---|---|
| 0 Agriculture, 1 Crude oil and gas, 2 Coal and other mining | 12.55 | 10.57 |
| 3 Food | 2.62 | 2.62 |
| 4 Light manufacturing | 5.88 | 10.57 |
| 5 Chemicals, refined fuels, metals | 12.55 | 10.57 |
| 6 Machinery, electronics, vehicles | 5.88 | 5.19 |

The class map is [2, 2, 2, 0, 2, 2, 1] (was [2, 2, 2, 0, 1, 2, 1]); the P01 prior is 2.62 to 10.57.
`python/tests/test_econ_pack.py::test_rust_theta_defaults_follow_the_estimator` ties the fixture export
of the defaults and `ceteris.calibrate.gravity.CLASSES` and `THETA_DEFAULT` to the estimator.

Effects:

- Re-blessed `tests/golden/p2-econ.txt` (state hashes of the 1200-tick fixture run) and the fixture
  export `tests/golden/p2-fixture` (`goods`, `params.json`, the three kernels and `provinces`, whose
  base prices and kernels depend on theta) with its GE reference, because every traded good except
  food moved.
- Stability region of the price rule (`specs/trade/SPEC.md`): kappa1 limits rise to 0.141 to 0.169 at
  theta 10.57, 0.250 to 0.307 at 5.19 (food unchanged). The default (kappa1 0.05) sits at 0.10 to 0.30
  of its limit (was 0.10 to 0.40). `price_rule_stability.rs` models the small origin at E = 11.57; three
  of its twenty probe points moved to keep the 10% margin from the boundary.
- V1 maxima: price 8.1e-6, wage 6.5e-6, flow units 1.5e-5, flow value 1.9e-5 (tolerance 1e-2). A small
  deviation decays by 0.99597 per tick frictionless and 0.99636 in the default mode. The uniqueness
  bound is 0.922 (was 0.932).

### BEHAVIOUR: P2 economic core migrated onto ADRs 0015 to 0023

Model changes (each with its ADR; the econ and trade specs carry the equations):

- 0015 Trade flows in value with a dimensionless gravity kernel: destinations spread expenditure
  over origins by Eaton-Kortum shares on K p_o^-theta, buyers pay the origin price (with tariff)
  at dispatch. Tariffs sit inside destination spending.
- 0016 Origin markets clear across ticks: orders are filled against output and merchant
  inventory; unfilled spending stays with the buyer, with no backlog. `route.rs`, `transit.rs` and
  `Kernel::access` are gone.
- 0017 Route-choice trade costs: deferred past P2 (owner, 2026-10-24). S05 least-cost legs stay
  the default and `Network.route_taus` stays `None`; the module stays in the tree, tested and off.
- 0018 and 0023 Sector trade elasticities: P01 is a theta per traded good, in classes food 2.62,
  goods 4 and 6 5.88, goods 0, 1, 2, 5 12.55 (Caliendo and Parro 2015, 99% sample column). ADR
  0023 (the classes and their values) is an agent default under 22.2, not an owner decision.
- 0019 Expected inflation in the price and wage rules (P45 gain 0.006).
- 0020 Putty-clay coefficients and a same-tick chain for local goods; rationing modes include
  S11 Mixed (Pichler and Farmer 2022, Algorithm 2).
- 0021 PIGL household demand over three categories (goods 0 and 3; 1, 2, 4, 5, 6; 7, 8, 9) with
  lognormal pop income (PIGL parameters P46, P47); the consumption rule (P37) is spend-all
  in P2 (m = 1, lambda = 0).
- 0022 Uniqueness check (AAL 2024 Theorem 1) before V1, static nesting gate, direct estimation of
  theta, border friction and mode costs (estimation lands with PLAN Task 18).

Owner decisions (2026-10-24):

- Order-up-to rule on inventory position (stock + on order) with target (1 + cover + L) months
  of use.
- Buyers use the delivered unit price q_d = 1/alpha_d in household demand, input orders and p_VA.
- Route choice deferred past P2 (ADR 0017).
- kappa1 0.05 (P03a) and gain 0.006 (P45); kappa2 0 unchanged.
- S11 Mixed rationing mode added; it fills as Priority until P4 adds essential consumption levels.

Goldens re-blessed (`CETERIS_BLESS=1`): `tests/golden/p2-econ.txt` (every state hash changes:
new state layout, sourcing, markets and pipelines) and `tests/golden/p2-fixture/` (export format
6, per-good theta, delivered-price inputs, PIGL parameters, new `pigl_check.arrow`, and the
reference solution of the new model). The three tests held back since Task 1
(`p2_fixture_matches_golden_hashes`, `fixture_export_is_current`,
`test_fixture_reference_is_current`) run again.

V1 maxima from the blessed run (fixture, frictionless vs reference): price 3.14e-5, wage 2.54e-5,
flow units 5.80e-5, flow value 7.57e-5 (tolerance 1e-2). A small deviation from the equilibrium
decays by 0.99644 per tick frictionless and 0.99676 in the default mode.

Stability of the price rule (specs/trade/SPEC.md, Stability region): first kappa2 that fails, with
the kappa1 limit as kappa2 goes to 0, default mode / frictionless. The default (kappa1 0.05,
kappa2 0) lies on the kappa2 = 0 edge, which counts as inside.

| Good | theta_g | s_g | kappa1 limit | kappa2 limit at kappa1 0.05 (default) | at kappa1 0.02 |
|---|---|---|---|---|---|
| 0 Agriculture | 12.55 | 3 | 0.144 / 0.130 | 0.083 / 0.077 | 0.109 / 0.105 |
| 1 Crude oil and gas | 12.55 | 1 | 0.145 / 0.132 | 0.049 / 0.059 | 0.016 / 0.080 |
| 2 Coal and other mining | 12.55 | 2 | 0.144 / 0.130 | 0.077 / 0.071 | 0.040 / 0.097 |
| 3 Food | 2.62 | 2 | 0.507 / 0.368 | 0.392 / 0.347 | 0.040 / 0.380 |
| 4 Light manufacturing | 5.88 | 2 | 0.278 / 0.230 | 0.189 / 0.173 | 0.040 / 0.202 |
| 5 Chemicals, refined fuels, metals | 12.55 | 2 | 0.143 / 0.124 | 0.077 / 0.068 | 0.031 / 0.095 |
| 6 Machinery, electronics, vehicles | 5.88 | 2 | 0.278 / 0.230 | 0.189 / 0.173 | 0.040 / 0.202 |
