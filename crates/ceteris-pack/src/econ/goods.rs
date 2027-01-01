//! The list of goods a pack is built with: which industries make each, where its producers stand and
//! what it weighs per value (specs/econ/SPEC.md, Goods).

use std::collections::BTreeMap;
use std::path::Path;

use crate::read::baci::{baci_by_product, read_hs_cpa};
use crate::read::wdi::Names;

/// The group of industries in the national accounts that a good belongs to, by which WDI gives
/// value added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Farming, forestry and fishing.
    Agriculture,
    /// Industry less manufacturing: mining, utilities and construction.
    OtherIndustry,
    /// Manufacturing.
    Manufacturing,
    /// Services.
    Services,
}

/// One good.
#[derive(Debug)]
pub struct Good {
    /// Its name in the pack's tables.
    pub name: &'static str,
    /// The ICIO industries that make it, under the names of every edition.
    pub industries: &'static [&'static str],
    /// Its group in the national accounts.
    pub group: Group,
    /// P02, the months of sales that sellers keep in stock, the prior's start (trade SPEC, Parameters;
    /// TradeParams::coverage); 0 for a local good.
    pub coverage: f64,
}

/// A list of goods.
#[derive(Debug)]
pub struct Goods {
    /// The goods, in the order of their ids.
    pub list: &'static [Good],
    /// The goods traded between countries are the first `traded`; the rest are local.
    pub traded: usize,
}

/// What an ICIO industry maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Industry {
    /// The good it is made in.
    Good(usize),
    /// Shared between oil and gas and coal (the combined B05_06 of earlier editions); the ICIO
    /// aggregation splits it by EIA 2000 production values at Pink Sheet prices.
    Split,
}

/// The ten goods of P2.
pub static TEN: Goods = Goods {
    list: &[
        Good {
            name: "Agriculture",
            industries: &["A01", "A02", "A03", "A01_02"],
            group: Group::Agriculture,
            coverage: 3.0,
        },
        Good {
            name: "Crude oil, gas and refined fuels",
            industries: &["B06", "B09", "C19"],
            group: Group::OtherIndustry,
            coverage: 1.0,
        },
        Good {
            name: "Coal and other mining",
            industries: &["B05", "B07", "B08", "B07_08"],
            group: Group::OtherIndustry,
            coverage: 2.0,
        },
        Good {
            name: "Food",
            industries: &["C10T12"],
            group: Group::Manufacturing,
            coverage: 2.0,
        },
        Good {
            name: "Light manufacturing",
            industries: &["C13T15", "C16", "C17_18", "C31T33"],
            group: Group::Manufacturing,
            coverage: 2.0,
        },
        Good {
            name: "Chemicals and metals",
            industries: &["C20", "C21", "C22", "C23", "C24", "C24A", "C24B", "C25"],
            group: Group::Manufacturing,
            coverage: 2.0,
        },
        Good {
            name: "Machinery, electronics and vehicles",
            industries: &["C26", "C27", "C28", "C29", "C30", "C301", "C302T309"],
            group: Group::Manufacturing,
            coverage: 2.0,
        },
        Good {
            name: "Electricity and utilities",
            industries: &["D", "E"],
            group: Group::OtherIndustry,
            coverage: 0.0,
        },
        Good {
            name: "Construction",
            industries: &["F"],
            group: Group::OtherIndustry,
            coverage: 0.0,
        },
        Good {
            name: "Services",
            industries: &[
                "G", "H49", "H50", "H51", "H52", "H53", "I", "J58T60", "J61", "J62_63", "K", "L",
                "M", "N", "O", "P", "Q", "R", "S", "T",
            ],
            group: Group::Services,
            coverage: 0.0,
        },
    ],
    traded: 7,
};

/// One good for each industry of the ICIO 2025 edition (ADRs 0271 and 0273), in its order but for mining services, which the HS has no
/// lines for: they come first among the local goods. The combined industries of earlier editions have no good.
pub static FIFTY: Goods = Goods {
    list: &[
        one("Crops and livestock", &["A01"], Group::Agriculture, 3.0),
        one("Forestry", &["A02"], Group::Agriculture, 3.0),
        one("Fishing", &["A03"], Group::Agriculture, 3.0),
        one("Coal", &["B05"], Group::OtherIndustry, 2.0),
        one("Crude oil and gas", &["B06"], Group::OtherIndustry, 1.0),
        one("Metal ores", &["B07"], Group::OtherIndustry, 2.0),
        one(
            "Stone, sand and other minerals",
            &["B08"],
            Group::OtherIndustry,
            2.0,
        ),
        one("Food", &["C10T12"], Group::Manufacturing, 2.0),
        one(
            "Textiles and clothes",
            &["C13T15"],
            Group::Manufacturing,
            2.0,
        ),
        one("Wood", &["C16"], Group::Manufacturing, 2.0),
        one("Paper and printing", &["C17_18"], Group::Manufacturing, 2.0),
        one("Refined fuels", &["C19"], Group::Manufacturing, 1.0),
        one("Chemicals", &["C20"], Group::Manufacturing, 2.0),
        one("Medicines", &["C21"], Group::Manufacturing, 2.0),
        one("Rubber and plastics", &["C22"], Group::Manufacturing, 2.0),
        one(
            "Glass, cement and ceramics",
            &["C23"],
            Group::Manufacturing,
            2.0,
        ),
        one("Iron and steel", &["C24A"], Group::Manufacturing, 2.0),
        one("Other metals", &["C24B"], Group::Manufacturing, 2.0),
        one("Metal products", &["C25"], Group::Manufacturing, 2.0),
        one(
            "Computers and electronics",
            &["C26"],
            Group::Manufacturing,
            2.0,
        ),
        one("Electrical equipment", &["C27"], Group::Manufacturing, 2.0),
        one("Machinery", &["C28"], Group::Manufacturing, 2.0),
        one("Motor vehicles", &["C29"], Group::Manufacturing, 2.0),
        one("Ships", &["C301"], Group::Manufacturing, 2.0),
        one(
            "Trains and aircraft",
            &["C302T309"],
            Group::Manufacturing,
            2.0,
        ),
        one(
            "Furniture and other goods",
            &["C31T33"],
            Group::Manufacturing,
            2.0,
        ),
        one("Mining services", &["B09"], Group::OtherIndustry, 0.0),
        one(
            "Electricity and gas supply",
            &["D"],
            Group::OtherIndustry,
            0.0,
        ),
        one("Water and waste", &["E"], Group::OtherIndustry, 0.0),
        one("Construction", &["F"], Group::OtherIndustry, 0.0),
        one("Trade and repair", &["G"], Group::Services, 0.0),
        one(
            "Land transport and pipelines",
            &["H49"],
            Group::Services,
            0.0,
        ),
        one("Water transport", &["H50"], Group::Services, 0.0),
        one("Air transport", &["H51"], Group::Services, 0.0),
        one(
            "Warehouses and transport support",
            &["H52"],
            Group::Services,
            0.0,
        ),
        one("Post and couriers", &["H53"], Group::Services, 0.0),
        one("Hotels and restaurants", &["I"], Group::Services, 0.0),
        one(
            "Publishing and broadcasting",
            &["J58T60"],
            Group::Services,
            0.0,
        ),
        one("Telecommunications", &["J61"], Group::Services, 0.0),
        one(
            "Computing and information",
            &["J62_63"],
            Group::Services,
            0.0,
        ),
        one("Finance and insurance", &["K"], Group::Services, 0.0),
        one("Real estate", &["L"], Group::Services, 0.0),
        one("Professional services", &["M"], Group::Services, 0.0),
        one("Business support", &["N"], Group::Services, 0.0),
        one(
            "Public administration and defence",
            &["O"],
            Group::Services,
            0.0,
        ),
        one("Education", &["P"], Group::Services, 0.0),
        one("Health and social work", &["Q"], Group::Services, 0.0),
        one("Arts and recreation", &["R"], Group::Services, 0.0),
        one("Other services", &["S"], Group::Services, 0.0),
        one("Work in households", &["T"], Group::Services, 0.0),
    ],
    traded: 26,
};

const fn one(
    name: &'static str,
    industries: &'static [&'static str],
    group: Group,
    coverage: f64,
) -> Good {
    Good {
        name,
        industries,
        group,
        coverage,
    }
}

/// ICIO industries of a two-digit ISIC Rev 4 division: one, or the two that share it.
fn division_industries(division: &str) -> &'static [&'static str] {
    match division {
        "01" => &["A01"],
        "02" => &["A02"],
        "03" => &["A03"],
        "05" => &["B05"],
        "06" => &["B06"],
        "07" => &["B07"],
        "08" => &["B08"],
        "09" => &["B09"],
        "10" | "11" | "12" => &["C10T12"],
        "13" | "14" | "15" => &["C13T15"],
        "16" => &["C16"],
        "17" | "18" => &["C17_18"],
        "19" => &["C19"],
        "20" => &["C20"],
        "21" => &["C21"],
        "22" => &["C22"],
        "23" => &["C23"],
        "24" => &["C24A", "C24B"],
        "25" => &["C25"],
        "26" => &["C26"],
        "27" => &["C27"],
        "28" => &["C28"],
        "29" => &["C29"],
        "30" => &["C301", "C302T309"],
        "31" | "32" | "33" => &["C31T33"],
        "35" => &["D"],
        "36" | "37" | "38" | "39" => &["E"],
        "41" | "42" | "43" => &["F"],
        "45" | "46" | "47" => &["G"],
        "49" => &["H49"],
        "50" => &["H50"],
        "51" => &["H51"],
        "52" => &["H52"],
        "53" => &["H53"],
        "55" | "56" => &["I"],
        "58" | "59" | "60" => &["J58T60"],
        "61" => &["J61"],
        "62" | "63" => &["J62_63"],
        "64" | "65" | "66" => &["K"],
        "68" => &["L"],
        "69" | "70" | "71" | "72" | "73" | "74" | "75" => &["M"],
        "77" | "78" | "79" | "80" | "81" | "82" => &["N"],
        "84" => &["O"],
        "85" => &["P"],
        "86" | "87" | "88" => &["Q"],
        "90" | "91" | "92" | "93" => &["R"],
        "94" | "95" | "96" => &["S"],
        "97" | "98" | "99" => &["T"],
        _ => &[],
    }
}

impl Goods {
    /// The list with `n` goods, which is how a built pack says which one it has (RFC 0711).
    pub fn of_count(n: usize) -> Result<&'static Self, String> {
        ([&TEN, &FIFTY].into_iter())
            .find(|goods| goods.len() == n)
            .ok_or_else(|| format!("no list of {n} goods: 10 or 50"))
    }

    /// How many goods the list has.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// The goods of `group`.
    pub fn in_group(&self, group: Group) -> Vec<usize> {
        (0..self.len())
            .filter(|&g| self.list[g].group == group)
            .collect()
    }

    fn made_by(&self, industry: &str) -> Option<usize> {
        self.list
            .iter()
            .position(|g| g.industries.contains(&industry))
    }

    /// The good of crude oil and gas.
    pub fn oil_gas(&self) -> usize {
        self.made_by("B06").expect("oil and gas are goods")
    }

    /// The good of crops.
    pub fn crops(&self) -> usize {
        self.made_by("A01").expect("crops are a good")
    }

    /// The good of metals but iron and steel.
    pub fn metals(&self) -> usize {
        self.made_by("C24B").expect("metals are a good")
    }

    /// The good of coal, which other minerals may share.
    pub fn coal(&self) -> usize {
        self.made_by("B05").expect("coal is a good")
    }

    /// Whether importers' rates for primary goods apply to good `g`: SITC 0 to 4 and 68, which are what farms and mines bring in, food,
    /// refined fuels and metals but iron and steel (ADR 0092). A good that holds other things too is manufactured.
    pub fn primary(&self, g: usize) -> bool {
        let primary = |i: &&str| {
            matches!(i.as_bytes()[0], b'A' | b'B') || ["C10T12", "C19", "C24B"].contains(i)
        };
        g < self.traded && self.list[g].industries.iter().all(primary)
    }

    /// The good of the ten that good `g` was part of, whose parameters it takes where the pack has none of its own (RFC 0711).
    pub fn part_of_ten(&self, g: usize) -> u8 {
        let part = self.list[g].industries[0];
        let good = TEN.made_by(part).expect("the ten hold every industry");
        // mining services shared a traded good and are local now, as other work done where it is used
        let good = if g >= self.traded && good < TEN.traded {
            TEN.len() - 1
        } else {
            good
        };
        u8::try_from(good).expect("ten goods")
    }

    /// Whether good `g` can be stored for years (ADR 0091).
    pub fn storable(&self, g: usize) -> bool {
        let stored = |i: &&str| {
            matches!(i.as_bytes()[0], b'A' | b'B') || ["C19", "C20", "C24A", "C24B"].contains(i)
        };
        g < self.traded && self.list[g].industries.iter().any(stored)
    }

    /// The category of final demand of good `g` (ADR 0021): 0 farms' goods and food, 1 other traded goods, 2 local goods.
    pub fn category(&self, g: usize) -> u8 {
        let good = &self.list[g];
        match good.group {
            _ if g >= self.traded => 2,
            Group::Agriculture => 0,
            _ if good.industries.contains(&"C10T12") => 0,
            _ => 1,
        }
    }

    /// What an ICIO industry maps to.
    pub fn of_industry(&self, industry: &str) -> Option<Industry> {
        if industry == "B05_06" {
            return Some(Industry::Split);
        }
        self.made_by(industry).map(Industry::Good)
    }

    /// The goods of a two-digit ISIC Rev 4 division, in order; none for an unknown one.
    pub fn of_division(&self, division: &str) -> Vec<usize> {
        let mut goods: Vec<usize> = (division_industries(division).iter())
            .filter_map(|i| self.made_by(i))
            .collect();
        goods.dedup();
        goods
    }

    /// The goods of the ISIC section `letter`, in order.
    pub fn of_section(&self, letter: char) -> Vec<usize> {
        let makes = |g: &Good| g.industries.iter().any(|i| i.starts_with(letter));
        (0..self.len()).filter(|&g| makes(&self.list[g])).collect()
    }

    /// Good of a CPA 2.1 code of the OECD key (section letter, division, then any finer split such
    /// as C24A or C302_309); None for the unallocated `_X`.
    pub fn of_cpa(&self, code: &str) -> Option<usize> {
        let industry = match code.get(1..3)? {
            "24" => code,
            "30" if code != "C301" => "C302T309",
            division => division_industries(division).first()?,
        };
        self.made_by(industry)
    }

    /// The good of each HS 6-digit line, which the key gives one activity so that it lies wholly in
    /// one good; unallocated lines are left out.
    ///
    /// Sums over the lines run in key order, which is HS code order in the OECD key, the order of
    /// this map.
    pub fn hs<'a>(&self, hs_cpa: &'a Names) -> BTreeMap<&'a str, usize> {
        hs_cpa
            .iter()
            .filter_map(|(hs, code)| Some((hs.as_str(), self.of_cpa(code)?)))
            .collect()
    }

    /// Tonnes per USD for each good (0 for the local goods), from the BACI flows of `year`.
    pub fn weights(&self, baci: &Path, hs_key: &Path, year: i64) -> Result<Vec<f64>, String> {
        let hs_cpa = read_hs_cpa(hs_key)?;
        let lines = self.hs(&hs_cpa);
        let (tonnes, value) = baci_by_product(baci, year)?;
        let (mut t, mut v) = (vec![0.0; self.len()], vec![0.0; self.len()]);
        for (hs, good) in lines {
            t[good] += tonnes.get(hs).copied().unwrap_or(0.0);
            v[good] += value.get(hs).copied().unwrap_or(0.0);
        }
        let mut w = vec![0.0; self.len()];
        for g in 0..self.traded {
            w[g] = t[g] / v[g];
        }
        Ok(w)
    }
}
