//! The union entries and relabels of today's currency table (RFC 0472, ADR 0671).

use ceteris_pack::econ::currencies::{CONFIG, parse, start};
use ceteris_run::{CurrencyChange, CurrencyPeriod, ReplayError, currency_changes};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

fn table() -> (Vec<String>, Vec<Vec<CurrencyPeriod>>) {
    let map = parse(CONFIG, ORIGIN).expect("currencies.toml");
    let codes = map.keys().cloned().collect();
    let periods = map
        .values()
        .map(|ps| {
            ps.iter()
                .map(|p| CurrencyPeriod {
                    currency: p.currency.clone(),
                    from: p.from.clone().unwrap_or_default(),
                    to: p.to.clone().unwrap_or_default(),
                })
                .collect()
        })
        .collect();
    (codes, periods)
}

/// The table splits into 14 entries and 27 relabels (two of them Serbia's, listed for the 2010
/// origin by ADR 0816) and refuses nothing; an exit from a shared currency into a new code is
/// refused, naming its row.
#[test]
fn currency_table_splits_entries_from_relabels() {
    let (codes, periods) = table();
    let changes = currency_changes(&periods, &start(ORIGIN)).expect("no refused row");
    let mut entries: Vec<(&str, &str, &str)> = changes
        .iter()
        .filter_map(|c| match c {
            CurrencyChange::Entry { date, country, .. } => {
                let joined = periods[*country]
                    .iter()
                    .find(|p| &p.from == date)
                    .map_or("", |p| p.currency.as_str());
                Some((date.as_str(), codes[*country].as_str(), joined))
            }
            CurrencyChange::Relabel { .. } => None,
        })
        .collect();
    entries.sort();
    let got: Vec<(&str, &str)> = entries.iter().map(|&(_, c, j)| (c, j)).collect();
    let want = [
        ("TLS", "USD"),
        ("ECU", "USD"),
        ("GRC", "EUR"),
        ("SLV", "USD"),
        ("SVN", "EUR"),
        ("CNM", "EUR"),
        ("CYP", "EUR"),
        ("MLT", "EUR"),
        ("SVK", "EUR"),
        ("EST", "EUR"),
        ("LVA", "EUR"),
        ("LTU", "EUR"),
        ("HRV", "EUR"),
        ("BGR", "EUR"),
    ];
    assert_eq!(got, want, "{entries:?}");
    let relabels = changes
        .iter()
        .filter(|c| matches!(c, CurrencyChange::Relabel { .. }))
        .count();
    assert_eq!(relabels, 27);

    // Greece leaving the euro for a new drachma in 2030, the euro's other users staying
    let grc = codes.iter().position(|c| c == "GRC").expect("GRC");
    let mut exit = periods.clone();
    exit[grc].last_mut().expect("periods").to = "2030-01-01".into();
    exit[grc].push(CurrencyPeriod {
        currency: "GRN".into(),
        from: "2030-01-01".into(),
        to: String::new(),
    });
    assert!(matches!(
        currency_changes(&exit, &start(ORIGIN)),
        Err(ReplayError::Currency { country, ref date, .. }) if country == grc && date == "2030-01-01"
    ));
}
