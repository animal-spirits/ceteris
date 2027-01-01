//! International admissions under annual caps (P4 Branch D2, ADR 0109, `specs/pop/SPEC.md`,
//! Migration). A destination receives applications `A_od` from the logit, admits up to its room
//! proportionally to `A_od (1 + M_od)^chi`, `M_od` the persons of the origin it has (ADR 1323), and a fraction `z` of the rejected migrate
//! irregularly. Counts are exact integers; `admitted + irregular + stay = A_od` per entry, the
//! roundings carried (ADR 0931). The migration system 227 ([`crate::migration`]) rations each
//! destination's applications here.

use crate::rounding::carried_split;

/// Monthly ticks per year.
const MONTHS: u64 = 12;

/// Per-destination cap `Q_d` (persons per year) and admissions so far this year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Account {
    pub cap: u64,
    pub used: u64,
}

impl Account {
    pub const fn uncapped() -> Self {
        Self {
            cap: u64::MAX,
            used: 0,
        }
    }

    /// A cap that takes force in `month` (0..12): the months before it have spent their part, so
    /// the rest of the year has room for the rest of the cap, whoever came before.
    pub fn from_month(cap: u64, month: u64) -> Self {
        let used = u128::from(cap) * u128::from(month % MONTHS) / u128::from(MONTHS);
        Self {
            cap,
            used: used as u64,
        }
    }

    /// Admissions still available at `month` (0..12): `Q_d (month + 1) / 12` minus those used, so
    /// unspent monthly room carries within the year.
    pub fn room(&self, month: u64) -> u64 {
        let cum =
            (u128::from(self.cap) * u128::from(month % MONTHS + 1) / u128::from(MONTHS)) as u64;
        cum.saturating_sub(self.used)
    }

    pub fn record(&mut self, admitted: u64) {
        self.used += admitted;
    }

    pub fn new_year(&mut self) {
        self.used = 0;
    }
}

/// Admission outcome by entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rationed {
    pub admitted: Vec<u64>,
    pub irregular: Vec<u64>,
    pub stay: Vec<u64>,
}

/// The rounding carries of one destination country's admissions (ADR 0931): per entry
/// applying to it, in the order of the applications, its admitted and irregular carry (exact
/// cumulative persons less integer ones), and the country's irregular-total carry, in
/// [-0.5, 0.5].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carries {
    /// Admission carry per entry.
    pub admitted: Vec<f64>,
    /// Irregular carry per entry.
    pub irregular: Vec<f64>,
    /// The country's irregular-total carry.
    pub total: f64,
}

impl Carries {
    /// Zero carries for `n` entries: the start of a run.
    pub fn zero(n: usize) -> Self {
        Self {
            admitted: vec![0.0; n],
            irregular: vec![0.0; n],
            total: 0.0,
        }
    }
}

/// Rations `applications` (one per choice-set entry applying) to `room` with diaspora
/// preference `chi` on `stock`, the persons of each origin there, then sends a share `z` of the rejected to irregular
/// migration, carrying both roundings (ADR 0931). Where the room binds, the integer room is the
/// carried split ([`carried_split`]) of the entries' exact rationed admissions, each capped at
/// its applications; the irregular total is `min(R, max(0, round(z R + k)))` of the rejected
/// `R`, its carry `k` held to [-0.5, 0.5], split over the entries on their rejected, each
/// capped at its rejected count. Where it does not bind every applicant is admitted and no
/// carry moves. Deterministic: sequential, fixed order.
pub fn ration(
    applications: &[u64],
    stock: &[u64],
    room: u64,
    chi: f64,
    z: f64,
    carry: &mut Carries,
) -> Rationed {
    let n = applications.len();
    assert!(
        carry.admitted.len() == n && carry.irregular.len() == n && stock.len() == n,
        "one stock and carry per application"
    );
    let total: u64 = applications.iter().sum();
    if total <= room {
        return Rationed {
            admitted: applications.to_vec(),
            irregular: vec![0; n],
            stay: vec![0; n],
        };
    }
    let mut admitted = vec![0u64; n];
    if room > 0 {
        let w: Vec<f64> = applications
            .iter()
            .zip(stock)
            .map(|(&a, &m)| a as f64 * libm::pow(1.0 + m as f64, chi))
            .collect();
        let exact = proportional(applications, &w, room);
        let room_f = room as f64;
        let weight: Vec<f64> = exact.iter().map(|&x| x / room_f).collect();
        carried_split(
            room,
            room_f,
            &weight,
            Some(applications),
            &mut carry.admitted,
            &mut admitted,
        );
    }
    let rejected: Vec<u64> = applications
        .iter()
        .zip(&admitted)
        .map(|(a, d)| a - d)
        .collect();
    let rejected_total: u64 = rejected.iter().sum();
    let x = z * rejected_total as f64 + carry.total;
    let irregular_total = crate::pop::carried(x, rejected_total);
    carry.total = (x - irregular_total as f64).clamp(-0.5, 0.5);
    let mut irregular = vec![0u64; n];
    let r = rejected_total as f64;
    let weight: Vec<f64> = rejected.iter().map(|&k| k as f64 / r).collect();
    carried_split(
        irregular_total,
        z * r,
        &weight,
        Some(&rejected),
        &mut carry.irregular,
        &mut irregular,
    );
    let stay = rejected
        .iter()
        .zip(&irregular)
        .map(|(r, i)| r - i)
        .collect();
    Rationed {
        admitted,
        irregular,
        stay,
    }
}

/// The exact admissions of `room` over origins in proportion to `w`, no origin above its
/// application count (water-filling). Requires `room < sum(applications)`.
fn proportional(applications: &[u64], w: &[f64], room: u64) -> Vec<f64> {
    let k = applications.len();
    let mut exact = vec![0.0; k];
    let mut fixed: Vec<bool> = applications.iter().map(|&a| a == 0).collect();
    let mut left = room as f64;
    loop {
        let wsum: f64 = (0..k).filter(|&o| !fixed[o]).map(|o| w[o]).sum();
        let capped: Vec<usize> = (0..k)
            .filter(|&o| !fixed[o] && left * w[o] / wsum >= applications[o] as f64)
            .collect();
        if capped.is_empty() {
            for o in (0..k).filter(|&o| !fixed[o]) {
                exact[o] = left * w[o] / wsum;
            }
            break;
        }
        for o in capped {
            exact[o] = applications[o] as f64;
            fixed[o] = true;
            left -= exact[o];
        }
    }
    exact
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn infinite_caps_equal_the_pure_logit() {
        let a = [120, 0, 7, 3000];
        let r = ration(
            &a,
            &[10, 20, 0, 50],
            Account::uncapped().room(0),
            4.0,
            0.1,
            &mut Carries::zero(4),
        );
        assert_eq!(r.admitted, a);
        assert!(r.irregular.iter().chain(&r.stay).all(|&x| x == 0));
    }

    #[test]
    fn diaspora_weight_raises_the_admission_rate() {
        let a = [1000, 1000];
        // 15 compatriots for each of the other's: 16^0.25 = 2 times the chance
        let r = ration(&a, &[0, 15], 900, 0.25, 0.0, &mut Carries::zero(2));
        assert_eq!(r.admitted, [300, 600]);
        let flat = ration(&a, &[0, 15], 1000, 0.0, 0.0, &mut Carries::zero(2));
        assert_eq!(flat.admitted, [500, 500]);
    }

    #[test]
    fn a_preferred_origin_is_never_admitted_above_its_applications() {
        let r = ration(
            &[100, 1000],
            &[1000, 0],
            1050,
            1.0,
            0.0,
            &mut Carries::zero(2),
        );
        assert_eq!(r.admitted, [100, 950]);
    }

    /// ADR 0931 with a binding cap: admitted persons equal the room each month; irregular
    /// migration from applications of one person each, at `z = 0.1`, records its expectation
    /// within one half for the destination country over ten years (rounding per application
    /// gave none), and no entry gets more irregular migrants than its rejected applicants.
    #[test]
    fn a_binding_cap_records_its_irregular_migration() {
        let n = 7;
        let mut carry = Carries::zero(n);
        let stock = [0, 1, 0, 3, 0, 0, 2];
        let a = vec![1u64; n];
        let room = 3;
        let (mut irregular, mut exact) = (0u64, 0.0f64);
        for month in 0..120 {
            let r = ration(&a, &stock, room, 1.0, 0.1, &mut carry);
            assert_eq!(r.admitted.iter().sum::<u64>(), room, "month {month}");
            for (i, &ai) in a.iter().enumerate() {
                assert!(
                    r.irregular[i] <= ai - r.admitted[i],
                    "month {month} entry {i}"
                );
                assert_eq!(r.admitted[i] + r.irregular[i] + r.stay[i], ai);
            }
            irregular += r.irregular.iter().sum::<u64>();
            exact += 0.1 * (n as u64 - room) as f64;
            assert!(
                (irregular as f64 - exact).abs() <= 0.5 + 1e-9,
                "month {month}: {irregular} irregular against {exact}"
            );
            assert!((-0.5..=0.5).contains(&carry.total));
        }
        assert_eq!(irregular, 48);
    }

    #[test]
    fn room_carries_within_the_year_and_resets() {
        let mut acc = Account { cap: 1200, used: 0 };
        assert_eq!(acc.room(0), 100);
        acc.record(40);
        assert_eq!(acc.room(1), 160);
        acc.new_year();
        assert_eq!(acc.room(0), 100);
        assert_eq!(Account { cap: 1200, used: 0 }.room(11), 1200);
        // one that comes in July leaves half of its year
        let july = Account::from_month(1200, 6);
        assert_eq!((july.room(6), july.room(11)), (100, 600));
    }

    proptest! {
        #[test]
        fn admissions_never_exceed_the_cap_and_shares_sum_to_one(
            a in prop::collection::vec(0u64..100_000, 1..12),
            s in prop::collection::vec(0u64..10_000_000, 12),
            room in 0u64..400_000,
            chi in 0.0f64..1.0,
            z in 0.0f64..0.2,
        ) {
            let mut carry = Carries::zero(a.len());
            let r = ration(&a, &s[..a.len()], room, chi, z, &mut carry);
            prop_assert!((-0.5..=0.5).contains(&carry.total));
            let total: u64 = a.iter().sum();
            let adm: u64 = r.admitted.iter().sum();
            prop_assert_eq!(adm, total.min(room));
            for (o, &n) in a.iter().enumerate() {
                prop_assert!(r.admitted[o] <= n);
                prop_assert_eq!(r.admitted[o] + r.irregular[o] + r.stay[o], n);
                prop_assert!(r.irregular[o] <= n - r.admitted[o]);
            }
            if adm > 0 {
                let shares: f64 = r.admitted.iter().map(|&d| d as f64 / adm as f64).sum();
                prop_assert!((shares - 1.0).abs() < 1e-9);
            }
        }
    }
}
