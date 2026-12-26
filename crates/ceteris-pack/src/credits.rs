//! Data credits (ADR 0217): the licence and attribution of every source a pack is built from,
//! generated from `sources.toml`, never typed. The app's Credits screen, `ceteris pack credits`
//! and the release's `DATA-CREDITS.txt` all read this list.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use toml::Table;

/// `sources.toml` as of this build, so a release binary credits its sources without a checkout.
pub const SOURCES_TOML: &str = include_str!("../config/sources.toml");

/// One source's credit, as its `[[source]]` entry in `sources.toml` gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credit {
    /// The source's id, as a pack manifest names it.
    pub id: String,
    /// The dataset's name.
    pub name: String,
    /// Who publishes it.
    pub provider: String,
    /// The licence it is used under.
    pub licence: String,
    /// Where the licence text is published.
    pub licence_url: String,
    /// The attribution line the licence asks for.
    pub attribution: String,
}

/// The credits of the sources in `used` (a pack manifest's), or, with none, of every source that
/// can feed a pack (not rejected, not validation-only, attribution written); sorted by name. An
/// id in `used` that `sources` lacks, or whose attribution is still a template (`<...>`), is an
/// error: a pack must not show data it cannot credit.
pub fn credits(sources: &str, used: Option<&BTreeSet<String>>) -> Result<Vec<Credit>, String> {
    let table: Table = sources.parse().map_err(|e| format!("sources.toml: {e}"))?;
    let entries = table
        .get("source")
        .and_then(|v| v.as_array())
        .ok_or("sources.toml: no [[source]]")?;
    let field = |s: &Table, k: &str| -> Result<String, String> {
        s.get(k)
            .and_then(|v| v.as_str())
            .map(str::to_owned)
            .ok_or_else(|| format!("sources.toml: a source has no `{k}`"))
    };
    let mut out = Vec::new();
    for s in entries.iter().filter_map(|v| v.as_table()) {
        let id = field(s, "id")?;
        let keep = match used {
            Some(used) => used.contains(&id),
            None => {
                !matches!(field(s, "use")?.as_str(), "rejected" | "validation")
                    && !field(s, "attribution")?.contains('<')
            }
        };
        if keep {
            out.push(Credit {
                name: field(s, "name")?,
                provider: field(s, "provider")?,
                licence: field(s, "licence")?,
                licence_url: field(s, "licence_url")?,
                attribution: field(s, "attribution")?,
                id,
            });
        }
    }
    if let Some(used) = used {
        let known: BTreeSet<&str> = out.iter().map(|c| c.id.as_str()).collect();
        let missing: Vec<&str> = used
            .iter()
            .map(String::as_str)
            .filter(|id| !known.contains(id))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "sources.toml lacks pack sources: {}",
                missing.join(", ")
            ));
        }
        let templated: Vec<&str> = out
            .iter()
            .filter(|c| c.attribution.contains('<'))
            .map(|c| c.id.as_str())
            .collect();
        if !templated.is_empty() {
            return Err(format!(
                "sources.toml credits pack sources with an unfilled template: {}",
                templated.join(", ")
            ));
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    Ok(out)
}

/// The plain-text credits file: one block per source.
pub fn text(credits: &[Credit]) -> String {
    String::from(
        "Ceteris Paribus data credits\n\n\
         The data pack is built from these sources. Each keeps its own licence; the attribution \
         line is the credit the source asks for.\n",
    ) + &blocks(credits)
}

/// One block per source: name, provider, licence and attribution line.
pub fn blocks(credits: &[Credit]) -> String {
    let mut s = String::new();
    for c in credits {
        let _ = write!(
            s,
            "\n{}\n  Provider: {}\n  Licence: {} ({})\n  Attribution: {}\n",
            c.name, c.provider, c.licence, c.licence_url, c.attribution
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[[source]]
id = "b"
name = "Beta"
provider = "P"
licence = "CC-BY-4.0"
licence_url = "https://b"
attribution = "Credit B"
use = "primary"

[[source]]
id = "a"
name = "Alpha"
provider = "Q"
licence = "ODbL-1.0"
licence_url = "https://a"
attribution = "Credit A"
use = "complement"

[[source]]
id = "v"
name = "Held out"
provider = "R"
licence = "CC0-1.0"
licence_url = "https://v"
attribution = "-"
use = "validation"

[[source]]
id = "r"
name = "Rejected"
provider = "S"
licence = "proprietary"
licence_url = "https://r"
attribution = "-"
use = "rejected"
"#;

    fn ids(c: &[Credit]) -> Vec<&str> {
        c.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn without_a_pack_every_feeding_source_is_credited_by_name() {
        assert_eq!(ids(&credits(TOML, None).unwrap()), ["a", "b"]);
    }

    #[test]
    fn a_pack_credits_exactly_its_sources() {
        let used = BTreeSet::from(["b".to_string(), "v".to_string()]);
        assert_eq!(ids(&credits(TOML, Some(&used)).unwrap()), ["b", "v"]);
    }

    #[test]
    fn a_pack_source_missing_from_the_register_is_refused() {
        let used = BTreeSet::from(["x".to_string()]);
        assert!(credits(TOML, Some(&used)).unwrap_err().contains("x"));
    }

    #[test]
    fn the_text_carries_every_attribution() {
        let t = text(&credits(TOML, None).unwrap());
        assert!(t.contains("Credit A") && t.contains("Credit B") && t.contains("ODbL-1.0"));
    }

    #[test]
    fn the_shipped_register_credits_every_feeding_source() {
        let all = credits(SOURCES_TOML, None).unwrap();
        assert!(all.len() > 50);
        assert!(
            all.iter()
                .all(|c| !c.attribution.is_empty() && !c.attribution.contains('<'))
        );
    }

    #[test]
    fn a_template_credit_is_refused_for_a_pack_and_left_out_of_the_list() {
        let toml = TOML.replace("Credit B", "Credit <year>");
        let used = BTreeSet::from(["a".to_string(), "b".to_string()]);
        assert!(credits(&toml, Some(&used)).unwrap_err().contains(": b"));
        assert_eq!(ids(&credits(&toml, None).unwrap()), ["a"]);
    }

    // #936: only sources no pack reads yet keep a template (no edition or access date to name);
    // a pack that reads one is refused until its line is written
    #[test]
    fn only_sources_with_no_pinned_file_keep_a_template_credit() {
        let fetch: Table = include_str!("../config/fetch.toml").parse().unwrap();
        let pinned: BTreeSet<&str> = fetch["file"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["source"].as_str())
            .collect();
        let register: Table = SOURCES_TOML.parse().unwrap();
        let mut templated: Vec<&str> = register["source"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["attribution"].as_str().unwrap().contains('<'))
            .map(|s| s["id"].as_str().unwrap())
            .collect();
        templated.sort_unstable();
        assert!(
            templated.iter().all(|id| !pinned.contains(id)),
            "{templated:?}"
        );
        assert_eq!(
            templated,
            [
                "cia-factbook",
                "era5",
                "eurostat-bd",
                "eurostat-gov",
                "imf-data",
                "oecd-sdbs-bd",
                "oecd-stats"
            ]
        );
    }
}
