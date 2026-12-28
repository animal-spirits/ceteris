//! Currencies of the external-balance closure (ADR 0228, RFC 0366, ADRs 0403 to 0407): one
//! currency per country (union members share one), a mint, a financier and a reserve account per
//! currency, the exchange rate e_c and its anchoring expectation m_c, and each currency area's
//! expected inflation (RFC 0398). Off by default
//! (`EconWorld::with_currencies`). Without the rate rule every e_c stays at 1, and the layer moves
//! the real economy only through each area's expected inflation (ADR 0484).

/// The date each country's currency is read at (ADR 0526): the run's start, held for the run.
pub const CURRENCY_DATE: &str = "2000-01-01";

use ceteris_core::ledger::{AccountId, Flow, Ledger};
use ceteris_core::snapshot::{DecodeError, Decoder, Encoder};

use crate::fx::move_wide;
use crate::world::{Accounts, MINT, RESERVES, to_numeraire_wide};

/// Opens the currencies section of a snapshot, which follows the capital one. The sixth
/// version holds P184 itself where the fifth held each currency's Gamma_c (RFC 0498); earlier
/// ones are refused.
pub const SNAPSHOT_TAG: u32 = 0x3A6E_6F47;

/// The country of each pop, enterprise and province.
pub struct CountryOf {
    pub pop: Vec<usize>,
    pub enterprise: Vec<usize>,
    pub province: Vec<usize>,
    /// Each country's bank account; empty with banks off.
    pub bank: Vec<AccountId>,
    /// Each country's debt holders; empty with the fiscal system off.
    pub debt_holders: Vec<AccountId>,
}

/// The rate rule's parameters (P184, P185); present once `EconWorld::with_fx` switched it on.
#[derive(Clone, Debug, PartialEq)]
pub struct Fx {
    /// Gamma (P184). Gamma_c = Gamma / Y_c(t), per unit of the financier's balance of c, with
    /// Y_c(t) the area's annual potential output at this tick's posted prices
    /// ([`crate::fx::nominal_output`], RFC 0498).
    pub gamma: f64,
    /// Weight of the latest rate in the anchoring expectation, 1 - 2^(-1/h) for half-life h in
    /// months, while no central bank sets a rate.
    pub decay: f64,
    /// Per currency: its area's price index where the rate counts as in line with prices, that of the month the rule opened.
    pub base: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Currencies {
    /// Index of the numeraire currency: that of the country with the largest base nominal GDP.
    pub numeraire: u32,
    /// Currency of each country.
    pub of_country: Vec<u32>,
    /// Currency of each ledger account open when the layer was switched on; world accounts
    /// (transfer, foreign, transit) are numeraire.
    pub of_account: Vec<u32>,
    /// Per currency: the account holding minus all of it ever issued. The numeraire's is
    /// `Accounts::mint`.
    pub mint: Vec<AccountId>,
    /// Per currency: the financier taking the net currency sold across borders (F_c).
    pub financier: Vec<AccountId>,
    /// Per currency: its central bank's foreign reserves, an account of the numeraire currency
    /// (RFC 0454); the numeraire's own stays empty.
    pub reserve: Vec<AccountId>,
    /// Per currency: exchange rate, numeraire per unit; 1 at the base state.
    pub e: Vec<f64>,
    /// Per currency: the expectation m_c of the rate ([`crate::fx::anchor`]).
    pub m: Vec<f64>,
    /// The rate rule of system 231; `None` holds every rate where it is.
    pub fx: Option<Fx>,
    /// Per currency, once the money anchor has repriced (empty before): the local index and the
    /// money of the first repricing (I0, M0), and the level of the chained index (trade SPEC,
    /// Money-anchored rule; each currency anchors on its own money and local index).
    pub base_index: Vec<f64>,
    pub base_money: Vec<f64>,
    pub chain_level: Vec<f64>,
    /// Per currency area: expected inflation pi^e_a, log points per month, and the area's price
    /// index I_a at its last update (ADR 0484); the price and wage rules of the area's countries
    /// read pi^e_a.
    pub expected_inflation: Vec<f64>,
    pub price_level: Vec<f64>,
    /// Per currency: the country whose central bank sets its rate, fixed when the layer opens
    /// as its largest country by base nominal GDP ([`largest_in`]); a union entry keeps it (ADR
    /// 0676).
    pub bank: Vec<u32>,
    /// Per currency: whether a union entry left it with no country (ADR 0674). A retired
    /// currency keeps its index, its e and m frozen, and has no area and no balances.
    pub retired: Vec<bool>,
    /// Per country: the unit factor u_c (ADR 0713), 1 when the layer opens and multiplied by
    /// the cross rate at each of the country's union entries; static nominal references read
    /// at run time are read times it.
    pub unit: Vec<f64>,
}

/// The country of each ledger account `n` long that a country owns, `None` for world accounts
/// (mint, transit, transfer, foreign) and for accounts opened by the layer itself.
pub fn account_countries(
    n: usize,
    accounts: &Accounts,
    gateway_country: &[u16],
    countries: &CountryOf,
) -> Vec<Option<usize>> {
    let mut of = vec![None; n];
    let mut set = |ids: &[AccountId], country: &dyn Fn(usize) -> usize| {
        for (i, a) in ids.iter().enumerate() {
            of[a.0 as usize] = Some(country(i));
        }
    };
    let by_country = |i: usize| i;
    set(&accounts.rebate, &by_country);
    set(&accounts.dividend, &by_country);
    set(&accounts.government, &by_country);
    set(&countries.bank, &by_country);
    set(&countries.debt_holders, &by_country);
    set(&accounts.gateway, &|g| usize::from(gateway_country[g]));
    set(&accounts.pop, &|k| countries.pop[k]);
    set(&accounts.enterprise, &|e| countries.enterprise[e]);
    set(&accounts.market, &|i| countries.province[i]);
    of
}

/// Whether country `a` ranks before `b` by `gdp`, ties to the lower index.
fn larger(gdp: &[f64], a: usize, b: usize) -> bool {
    gdp[a] > gdp[b] || (gdp[a] == gdp[b] && a < b)
}

/// The country whose central bank sets the rate of currency `c`: the largest by base nominal GDP
/// of the countries `of_country` gives it, the lowest index on a tie; `None` where it has none.
/// Taking the first country by index let American Samoa set the dollar's rate (#1433).
pub(crate) fn largest_in(of_country: &[u32], gdp: &[f64], c: u32) -> Option<usize> {
    (0..of_country.len())
        .filter(|&k| of_country[k] == c)
        .reduce(|a, k| if larger(gdp, k, a) { k } else { a })
}

impl Currencies {
    /// Opens the currency accounts on `ledger` after every existing account and moves each
    /// non-numeraire currency's balances off the numeraire mint onto its own, so every
    /// currency's accounts sum to zero. `gdp` is each country's base nominal GDP,
    /// `gateway_country` the country of each gateway.
    pub fn open(
        ledger: &mut Ledger,
        accounts: &Accounts,
        of_country: Vec<u32>,
        gdp: &[f64],
        gateway_country: &[u16],
        countries: &CountryOf,
    ) -> Self {
        assert_eq!(of_country.len(), gdp.len());
        let n = of_country.iter().max().map_or(0, |&c| c as usize + 1);
        let unit = vec![1.0; of_country.len()];
        assert!(
            (0..n as u32).all(|c| of_country.contains(&c)),
            "currency indices must be dense"
        );
        let bank: Vec<u32> = (0..n as u32)
            .map(|c| largest_in(&of_country, gdp, c).expect("dense") as u32)
            .collect();
        let numeraire = (0..n as u32)
            .reduce(|a, c| {
                let (x, y) = (bank[a as usize], bank[c as usize]);
                if larger(gdp, y as usize, x as usize) {
                    c
                } else {
                    a
                }
            })
            .unwrap_or(0);

        let mut of_account: Vec<u32> =
            account_countries(ledger.n_accounts(), accounts, gateway_country, countries)
                .into_iter()
                .map(|k| k.map_or(numeraire, |k| of_country[k]))
                .collect();

        let mint: Vec<AccountId> = (0..n as u32)
            .map(|c| {
                if c == numeraire {
                    accounts.mint
                } else {
                    ledger.open_wide()
                }
            })
            .collect();
        let financier: Vec<AccountId> = (0..n).map(|_| ledger.open_wide()).collect();
        let reserve: Vec<AccountId> = (0..n).map(|_| ledger.open_wide()).collect();
        of_account.resize(ledger.n_accounts(), numeraire);
        for c in 0..n {
            of_account[financier[c].0 as usize] = c as u32;
            of_account[mint[c].0 as usize] = c as u32;
        }
        let this = Self {
            numeraire,
            of_country,
            of_account,
            mint,
            financier,
            reserve,
            e: vec![1.0; n],
            m: vec![1.0; n],
            fx: None,
            base_index: Vec::new(),
            base_money: Vec::new(),
            chain_level: Vec::new(),
            expected_inflation: vec![0.0; n],
            price_level: vec![1.0; n],
            bank,
            retired: vec![false; n],
            unit,
        };
        for a in 0..ledger.n_accounts() {
            let c = this.of_account[a] as usize;
            if c as u32 == numeraire || this.mint[c].0 as usize == a {
                continue;
            }
            let mut left = ledger.money_wide(AccountId(a as u32));
            while left != 0 {
                let step = left.clamp(-i128::from(i64::MAX), i128::from(i64::MAX));
                ledger.transfer(MINT, this.mint[c], accounts.mint, step as i64);
                left -= step;
            }
        }
        this
    }

    /// Country `k`'s central bank's reserves in numeraire value: its currency's reserve account,
    /// which union members share (RFC 0454).
    pub fn reserves(&self, ledger: &Ledger, k: usize) -> f64 {
        to_numeraire_wide(ledger.money_wide(self.reserve[self.of_country[k] as usize]))
    }

    /// Takes area `a`'s price index to `index`, over other goods or countries than before, which is no news of how dear its
    /// currency is. An index that is not finite, an area with no observation, changes nothing.
    pub fn retake_level(&mut self, a: usize, index: f64) {
        if index.is_finite() {
            if let Some(fx) = &mut self.fx {
                fx.base[a] *= index / self.price_level[a];
            }
            self.price_level[a] = index;
        }
    }

    /// The account that creates country `k`'s money.
    pub fn mint_of(&self, k: usize) -> AccountId {
        self.mint[self.of_country[k] as usize]
    }

    /// Sum of the balances of each currency's accounts; zero for every currency while payments
    /// stay in their own currency (RFC 0366, Invariants).
    pub fn balances(&self, ledger: &Ledger) -> Vec<i128> {
        let mut sums = vec![0i128; self.e.len()];
        for (a, &c) in self.of_account.iter().enumerate() {
            sums[c as usize] += ledger.money_wide(AccountId(a as u32));
        }
        sums
    }

    /// `amount` of currency `from` in currency `to`, rounded half to even; exact when the
    /// rates are equal.
    pub fn convert(&self, from: u32, to: u32, amount: i64) -> i64 {
        let (ef, et) = (self.e[from as usize], self.e[to as usize]);
        if ef == et {
            return amount;
        }
        (amount as f64 * ef / et).round_ties_even() as i64
    }

    /// Pays `amount` of `from`'s currency to `to`. Across currencies it goes through the
    /// financiers (RFC 0366, Conversion at the border): `from` pays its currency's financier,
    /// the financier of `to`'s currency pays `to` the converted amount, rounding staying with
    /// the financiers. Returns the amount `to` received, in its currency.
    pub fn cross(
        &self,
        ledger: &mut Ledger,
        flow: Flow,
        from: AccountId,
        to: AccountId,
        amount: i64,
    ) -> i64 {
        self.cross_by(from, to, amount, |from, to, amount| {
            if amount != 0 {
                ledger.transfer(flow, from, to, amount);
            }
        })
    }

    /// [`Currencies::cross`] whose payments `pay` makes, in turn and those of 0 too.
    pub(crate) fn cross_by(
        &self,
        from: AccountId,
        to: AccountId,
        amount: i64,
        mut pay: impl FnMut(AccountId, AccountId, i64),
    ) -> i64 {
        let (cf, ct) = (
            self.of_account[from.0 as usize],
            self.of_account[to.0 as usize],
        );
        if cf == ct {
            pay(from, to, amount);
            return amount;
        }
        let got = self.convert(cf, ct, amount);
        pay(from, self.financier[cf as usize], amount);
        pay(self.financier[ct as usize], to, got);
        got
    }

    /// A wide `amount` of currency `from` in currency `to`: `amount e_from / e_to` exactly,
    /// rounded half to even; `None` where a rate is not finite and positive or the value does
    /// not fit an `i128`.
    pub(crate) fn convert_wide(&self, from: usize, to: usize, amount: i128) -> Option<i128> {
        crate::exact::scale(amount, self.e[from], self.e[to])
    }

    /// Moves `balance` of `account` from currency `from` to `to` through the two mints (ADR
    /// 0674): the balance back to `from`'s mint, then its value at e_from / e_to from `to`'s mint,
    /// so each currency's accounts still sum to zero and the rounding stays on `to`'s mint.
    fn convert_account(&mut self, ledger: &mut Ledger, account: AccountId, from: usize, to: usize) {
        let b = ledger.money_wide(account);
        move_wide(ledger, MINT, account, self.mint[from], b);
        self.of_account[account.0 as usize] = to as u32;
        let got = self
            .convert_wide(from, to, b)
            .expect("an entry checks its conversions");
        move_wide(ledger, MINT, self.mint[to], account, got);
    }

    /// Country `country` enters the currency of `host` (RFC 0472, ADRs 0673, 0674, 0676):
    /// every account `owner` gives the country converts onto the host's currency U. A currency X
    /// left with no country hands its financier's balance to U's financier, its reserves to U's
    /// reserve account (to U's financier when U is the numeraire, which holds no reserves of its
    /// own), and retires; one that carries on keeps its bank unless the entrant was
    /// it, when the largest country left by base nominal GDP `gdp` takes it. Returns X and whether it retired. The caller
    /// checks that the two currencies differ and that the numeraire does not retire.
    pub fn enter(
        &mut self,
        ledger: &mut Ledger,
        owner: &[Option<usize>],
        gdp: &[f64],
        country: usize,
        host: usize,
    ) -> (usize, bool) {
        let (x, u) = (
            self.of_country[country] as usize,
            self.of_country[host] as usize,
        );
        assert_ne!(x, u, "an entry needs two currencies");
        for (a, _) in owner
            .iter()
            .enumerate()
            .filter(|(_, o)| **o == Some(country))
        {
            self.convert_account(ledger, AccountId(a as u32), x, u);
        }
        self.of_country[country] = u as u32;
        match largest_in(&self.of_country, gdp, x as u32) {
            Some(next) => {
                if self.bank[x] as usize == country {
                    self.bank[x] = next as u32;
                }
                (x, false)
            }
            None => {
                assert_ne!(x as u32, self.numeraire, "the numeraire cannot retire");
                let q = ledger.money_wide(self.financier[x]);
                move_wide(ledger, MINT, self.financier[x], self.mint[x], q);
                let got = self
                    .convert_wide(x, u, q)
                    .expect("an entry checks its conversions");
                move_wide(ledger, MINT, self.mint[u], self.financier[u], got);
                let r = ledger.money_wide(self.reserve[x]);
                let into = if u as u32 == self.numeraire {
                    self.financier[u]
                } else {
                    self.reserve[u]
                };
                move_wide(ledger, RESERVES, self.reserve[x], into, r);
                debug_assert_eq!(ledger.money_wide(self.mint[x]), 0);
                self.retired[x] = true;
                self.expected_inflation[x] = 0.0;
                (x, true)
            }
        }
    }

    /// Per currency, the country whose central bank sets its rate ([`Currencies::bank`]; union
    /// members follow the anchor's rate).
    pub fn bank_country(&self) -> Vec<usize> {
        self.bank.iter().map(|&k| k as usize).collect()
    }

    pub fn encode(&self, e: &mut Encoder) {
        e.u32(SNAPSHOT_TAG);
        e.u32(self.numeraire);
        e.u32s(&self.of_country);
        e.u32s(&self.of_account);
        e.u32s(&self.mint.iter().map(|a| a.0).collect::<Vec<_>>());
        e.u32s(&self.financier.iter().map(|a| a.0).collect::<Vec<_>>());
        e.u32s(&self.reserve.iter().map(|a| a.0).collect::<Vec<_>>());
        e.f64s(&self.e);
        e.f64s(&self.m);
        e.u8(u8::from(self.fx.is_some()));
        if let Some(fx) = &self.fx {
            e.f64(fx.gamma);
            e.f64(fx.decay);
            e.f64s(&fx.base);
        }
        e.f64s(&self.base_index);
        e.f64s(&self.base_money);
        e.f64s(&self.chain_level);
        e.f64s(&self.expected_inflation);
        e.f64s(&self.price_level);
        e.u32s(&self.bank);
        e.bools(&self.retired);
        e.f64s(&self.unit);
    }

    pub fn decode(d: &mut Decoder) -> Result<Self, DecodeError> {
        if d.u32()? != SNAPSHOT_TAG {
            return Err(DecodeError("currencies section tag".into()));
        }
        let ids = |v: Vec<u32>| v.into_iter().map(AccountId).collect::<Vec<_>>();
        let this = Self {
            numeraire: d.u32()?,
            of_country: d.u32s()?,
            of_account: d.u32s()?,
            mint: ids(d.u32s()?),
            financier: ids(d.u32s()?),
            reserve: ids(d.u32s()?),
            e: d.f64s()?,
            m: d.f64s()?,
            fx: None,
            base_index: Vec::new(),
            base_money: Vec::new(),
            chain_level: Vec::new(),
            expected_inflation: Vec::new(),
            price_level: Vec::new(),
            bank: Vec::new(),
            retired: Vec::new(),
            unit: Vec::new(),
        };
        let mut this = this;
        if d.u8()? != 0 {
            this.fx = Some(Fx {
                gamma: d.f64()?,
                decay: d.f64()?,
                base: d.f64s()?,
            });
        }
        this.base_index = d.f64s()?;
        this.base_money = d.f64s()?;
        this.chain_level = d.f64s()?;
        this.expected_inflation = d.f64s()?;
        this.price_level = d.f64s()?;
        this.bank = d.u32s()?;
        this.retired = d.bools()?;
        this.unit = d.f64s()?;
        let n = this.e.len();
        if this.m.len() != n
            || this.expected_inflation.len() != n
            || this.price_level.len() != n
            || this.mint.len() != n
            || this.financier.len() != n
            || this.reserve.len() != n
            || this.bank.len() != n
            || this.retired.len() != n
            || this.unit.len() != this.of_country.len()
            || this.unit.iter().any(|u| !(u.is_finite() && *u > 0.0))
            || this
                .bank
                .iter()
                .any(|&k| k as usize >= this.of_country.len())
        {
            return Err(DecodeError("currencies lengths".into()));
        }
        Ok(this)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 0498 D5: the fifth version held a Gamma_c per currency where the sixth holds P184,
    /// so a fifth-version section is refused at its tag.
    #[test]
    fn a_fifth_version_currencies_section_is_refused() {
        let mut e = Encoder::default();
        e.u32(0x3A6E_6F36);
        let bytes = e.into_bytes();
        let got = Currencies::decode(&mut Decoder::new(&bytes));
        assert_eq!(got, Err(DecodeError("currencies section tag".into())));
    }
}
