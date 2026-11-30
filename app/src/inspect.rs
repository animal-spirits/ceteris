//! Inspector rows (DESIGN 20.2): every attribute of one province, its county, and the freight
//! cost from the origin. Ports `app/src/Inspector.tsx`.

use crate::econ::View;
use crate::formats::{compact, decimal};
use crate::freight::Costs;
use crate::strings::tr;
use crate::web::{Counties, Disputed, Provinces, RESOURCE_GROUPS, TERRAIN};

pub struct Row {
    pub key: String,
    pub value: String,
    /// Set in the number face (ADR 0137).
    pub number: bool,
    /// A section heading; its value is empty.
    pub heading: bool,
}

fn text(key: &str, value: impl Into<String>) -> Row {
    Row {
        key: key.into(),
        value: value.into(),
        number: false,
        heading: false,
    }
}

fn heading(key: &str) -> Row {
    Row {
        heading: true,
        ..text(key, "")
    }
}

const EDUCATION: [&str; 3] = [
    "inspect-edu-below-secondary",
    "inspect-edu-secondary",
    "inspect-edu-tertiary",
];

/// The province panel (econ SPEC, App): markets, enterprises and pops of econ province `i`
/// at the view's tick (ADR 0208: panels show tick values and name the tick).
pub fn economy(v: &View, i: usize, date: &str) -> Vec<Row> {
    let goods = &v.layout.goods;
    let cell = |g: usize| i * goods.n() + g;
    let tick = v.tick.to_string();
    let mut rows = vec![heading(&tr(
        "inspect-economy",
        &[("tick", &tick), ("date", date)],
    ))];
    rows.push(heading(&tr("inspect-markets", &[])));
    rows.extend((0..goods.n()).map(|g| {
        let c = cell(g);
        number(
            &goods.name[g],
            format!(
                "{} · {} · {} · {}",
                compact(v.price[c]),
                compact(v.inventory[c]),
                compact(v.supply[c]),
                compact(v.demand[c])
            ),
        )
    }));
    rows.push(heading(&tr("inspect-enterprises", &[])));
    rows.extend(v.layout.ents_of(i).map(|e| {
        number(
            &goods.name[usize::from(v.layout.ent_good[e])],
            format!(
                "{} · {} · {}",
                compact(v.employment[e]),
                compact(v.output[e]),
                compact(v.profit[e])
            ),
        )
    }));
    rows.push(heading(&tr("inspect-pops", &[])));
    rows.extend(v.layout.pops_of(i).map(|k| {
        number(
            &tr(
                EDUCATION
                    .get(usize::from(v.layout.pop_edu[k]))
                    .copied()
                    .unwrap_or("inspect-edu-other"),
                &[],
            ),
            format!(
                "{} · {} · {}",
                compact(v.layout.labour_force[k]),
                compact(v.employed[k]),
                compact(v.income[k])
            ),
        )
    }));
    rows.push(number(&tr("inspect-wage", &[]), compact(v.wage[i])));
    rows
}

fn number(key: &str, value: impl Into<String>) -> Row {
    Row {
        number: true,
        ..text(key, value)
    }
}

fn yes_no(b: bool) -> String {
    tr(if b { "yes" } else { "no" }, &[])
}

fn km2(x: f64) -> String {
    tr("unit-km2", &[("value", &decimal(x, 0))])
}

fn metres(x: f64, digits: u8) -> String {
    tr("unit-m", &[("value", &decimal(x, digits))])
}

pub fn rows(
    p: &Provinces,
    i: usize,
    counties: Option<&Counties>,
    county: Option<u32>,
    costs: Option<&Costs>,
) -> Vec<Row> {
    let c = p.country[i] as usize;
    let mut rows = vec![
        text(&tr("inspect-province-id", &[]), &p.id[i]),
        text(
            &tr("inspect-country", &[]),
            format!("{} ({})", p.countries.name[c], p.countries.code[c]),
        ),
        text(&tr("inspect-sovereign", &[]), &p.countries.sovereign[c]),
        number(&tr("inspect-area", &[]), km2(p.area_km2[i])),
        number(&tr("inspect-elevation", &[]), metres(p.elev_mean_m[i], 0)),
        number(&tr("inspect-tri", &[]), metres(p.tri_m[i], 1)),
        text(&tr("inspect-terrain", &[]), TERRAIN[p.terrain[i] as usize]),
        text(&tr("inspect-coastal", &[]), yes_no(p.coastal[i])),
        number(&tr("inspect-ports", &[]), p.ports[i].to_string()),
        number(&tr("inspect-airports", &[]), p.airports[i].to_string()),
        text(&tr("inspect-rail", &[]), yes_no(p.rail[i])),
        text(&tr("inspect-dev-slice", &[]), yes_no(p.dev_slice[i])),
    ];
    rows.extend(RESOURCE_GROUPS.iter().enumerate().map(|(g, name)| {
        number(
            &tr("inspect-sites", &[("group", name)]),
            p.sites(Some(g), i).to_string(),
        )
    }));
    // A click near a border can hit a county clipped to the neighbouring province; show it only
    // if it nests here.
    if let (Some(k), Some(cs)) = (county.map(|k| k as usize), counties)
        && cs.province[k] as usize == i
    {
        let name = if cs.name[k].is_empty() {
            tr("inspect-unnamed", &[])
        } else {
            cs.name[k].clone()
        };
        rows.extend([
            text(&tr("inspect-county", &[]), name),
            text(&tr("inspect-county-level", &[]), &cs.level[k]),
            number(&tr("inspect-county-area", &[]), km2(cs.area_km2[k])),
            number(
                &tr("inspect-county-elevation", &[]),
                metres(cs.elev_mean_m[k], 0),
            ),
            number(&tr("inspect-county-tri", &[]), metres(cs.tri_m[k], 1)),
        ]);
    }
    if let Some(costs) = costs {
        rows.extend([
            text(&tr("inspect-origin", &[]), &p.name[costs.origin as usize]),
            number(
                &tr("inspect-freight", &[]),
                tr("unit-usd-per-t", &[("value", &decimal(costs.cost[i], 2))]),
            ),
            number(
                &tr("inspect-transit", &[]),
                tr(
                    "unit-days",
                    &[("value", &decimal(costs.hours[i] / 24.0, 1))],
                ),
            ),
        ]);
    }
    rows
}

/// The disputed area `k` under the pointer (ADR 0222): who held it on 1 January 2000 and who
/// claimed it, as `disputed_2000.toml` gives them, and its pedia page.
pub fn disputed(d: &Disputed, k: usize) -> Vec<Row> {
    let mut rows = vec![
        heading(&tr("inspect-disputed", &[])),
        text(&tr("inspect-area", &[]), &d.name[k]),
        text(&tr("inspect-disputed-kind", &[]), &d.kind[k]),
        text(&tr("inspect-disputed-held", &[]), &d.held_by[k]),
    ];
    if !d.claimed_by[k].is_empty() {
        rows.push(text(
            &tr("inspect-disputed-claimed", &[]),
            d.claimed_by[k].join(", "),
        ));
    }
    rows.extend([
        text(
            &tr("inspect-source", &[]),
            tr("inspect-disputed-source", &[]),
        ),
        // The pedia page id `tools/pedia` gives the area, not text.
        text(&tr("inspect-pedia", &[]), format!("Disputed {}", d.id[k])),
    ]);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disputed_area_names_its_holder_and_claimants() {
        let d = Disputed {
            id: vec!["B05".into(), "B49".into()],
            name: vec!["Jammu and Kashmir".into(), "UNDOF Zone".into()],
            kind: vec!["claim".into(), "buffer".into()],
            held_by: vec!["India".into(), "Syria".into()],
            claimed_by: vec![vec!["Pakistan".into()], vec![]],
        };
        let pairs = |k| -> Vec<(String, String)> {
            disputed(&d, k)
                .into_iter()
                .map(|r| (r.key, r.value))
                .collect()
        };
        let kashmir = pairs(0);
        assert!(kashmir.contains(&("Held by (2000)".into(), "India".into())));
        assert!(kashmir.contains(&("Claimed by".into(), "Pakistan".into())));
        assert!(kashmir.contains(&("Pedia".into(), "Disputed B05".into())));
        assert!(pairs(1).iter().all(|(key, _)| key != "Claimed by"));
    }
}
