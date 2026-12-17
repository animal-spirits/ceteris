//! The held-out files the scorer reads (RFC 0314; #741). Every file of a source classed H or R
//! in `sources.toml` is named here and nowhere else in `crates/`: it is the `read_by` of each in
//! `validation.toml`, and each reader opens its file through [`heldout::open`], so the register,
//! the pre-registration of an H source and the pinned sha256 are checked before a byte is parsed.
//! The parsing is the pack's reader of the file's format; only the opening is the scorer's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ceteris_pack::read::wdi::read_wdi;
use ceteris_pack::read::wid::{INCOME, WEALTH, read_wid};
use ceteris_pack::read::{ByYear, read_member};

use crate::heldout::{self, Refusal, Register};
use crate::mrio::{self, Mrio};

/// WDI GDP at PPP in current international dollars, `NY.GDP.MKTP.PP.CD` (source `wdi-ppp`, R):
/// the real GDP check (ADR 0098 as amended by ADRs 0285 and 0290).
pub const WDI_PPP: &str = "wdi_NY.GDP.MKTP.PP.CD.zip";
/// WID's bulk file (source `wid`, H): the wealth proxy check (ADR 0312).
pub const WID: &str = "wid_all_data.zip";
/// ADB MRIO, the 62-economy table of 2000 (source `adb-mrio`, R; #500, #758).
pub const ADB_MRIO: &str = "ADB-MRIO-2000_Mar2022-3.xlsx";
/// HMD's all-statistics download (source `hmd`, R; #502, RFC 0425).
pub const HMD: &str = "hmd_statistics_20261111.zip";

/// The cached path of `name` of `source` from the workspace at `root`, once the register allows
/// it and its digest matches.
fn open(root: &Path, cache: &Path, source: &str, name: &str) -> Result<PathBuf, Refusal> {
    heldout::open(&Register::load(root)?.target(source, name)?, cache)
}

fn read<T>(path: &Path, r: Result<T, String>) -> Result<T, Refusal> {
    r.map_err(|e| Refusal::Read(format!("{}: {e}", path.display())))
}

/// WDI `NY.GDP.MKTP.PP.CD` by ISO3 code and year.
pub fn wdi_ppp(root: &Path, cache: &Path) -> Result<BTreeMap<String, ByYear>, Refusal> {
    let path = open(root, cache, "wdi-ppp", WDI_PPP)?;
    read(&path, read_wdi(&path))
}

/// WID shares by ISO2 code, bottom 50%, middle 40% and top 10%: net personal wealth
/// (`shweal992j`) first, pre-tax national income (`sptinc992j`) second.
pub type WidShares = BTreeMap<String, [f64; 3]>;

/// WID's wealth and income shares of 2000 (see [`WidShares`]).
pub fn wid(root: &Path, cache: &Path) -> Result<(WidShares, WidShares), Refusal> {
    let path = open(root, cache, "wid", WID)?;
    Ok((
        read(&path, read_wid(&path, WEALTH))?,
        read(&path, read_wid(&path, INCOME))?,
    ))
}

/// The ADB MRIO table of 2000 on the 10 goods.
pub fn adb_mrio(root: &Path, cache: &Path) -> Result<Mrio, Refusal> {
    let path = open(root, cache, "adb-mrio", ADB_MRIO)?;
    read(&path, mrio::read(&path))
}

/// The text of each of `members` of HMD's zip, in that order.
pub fn hmd(root: &Path, cache: &Path, members: &[&str]) -> Result<Vec<String>, Refusal> {
    let path = open(root, cache, "hmd", HMD)?;
    members
        .iter()
        .map(|m| {
            let bytes = read(
                &path,
                read_member(&path, |n| n == *m).map_err(|e| format!("{m}: {e}")),
            )?;
            read(
                &path,
                String::from_utf8(bytes).map_err(|e| format!("{m}: {e}")),
            )
        })
        .collect()
}
