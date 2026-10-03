//! Parsing of geography specifications into ACS summary-file GEO_IDs.
//!
//! The table-based summary files key every row by a GEO_ID such as
//! `1400000US17031010100` (summary level 140 = tract). Users type
//! `tract:17031010100`, or `tract:17031*` for every tract in a county.

use std::fmt;

/// A geography type the tool understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    State,
    County,
    CountySubdivision,
    Place,
    Tract,
    BlockGroup,
    Zcta,
}

impl Level {
    fn from_name(s: &str) -> Option<Level> {
        Some(match s.to_ascii_lowercase().as_str() {
            "state" => Level::State,
            "county" => Level::County,
            "cousub" | "county-subdivision" | "town" | "township" => Level::CountySubdivision,
            "place" | "city" => Level::Place,
            "tract" => Level::Tract,
            "bg" | "blockgroup" | "block-group" => Level::BlockGroup,
            "zcta" | "zip" => Level::Zcta,
            _ => return None,
        })
    }

    /// GEO_ID prefix for this summary level in the ACS summary files.
    pub fn geo_prefix(self) -> &'static str {
        match self {
            Level::State => "0400000US",
            Level::County => "0500000US",
            Level::CountySubdivision => "0600000US",
            Level::Place => "1600000US",
            Level::Tract => "1400000US",
            Level::BlockGroup => "1500000US",
            Level::Zcta => "860Z200US",
        }
    }

    /// Number of digits in a full code of this level.
    pub fn code_len(self) -> usize {
        match self {
            Level::State => 2,
            Level::County => 5,
            Level::CountySubdivision => 10,
            Level::Place => 7,
            Level::Tract => 11,
            Level::BlockGroup => 12,
            Level::Zcta => 5,
        }
    }

    /// How many leading digits to share one contiguous fetch. Tracts are
    /// fetched a county at a time, counties a state at a time, and so on.
    fn group_len(self) -> usize {
        match self {
            Level::State => 0,
            Level::County | Level::Place => 2,
            Level::CountySubdivision | Level::Tract | Level::BlockGroup => 5,
            Level::Zcta => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Level::State => "state",
            Level::County => "county",
            Level::CountySubdivision => "county subdivision",
            Level::Place => "place",
            Level::Tract => "tract",
            Level::BlockGroup => "block group",
            Level::Zcta => "ZCTA",
        }
    }
}

/// One requested geography or set of geographies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaSpec {
    pub level: Level,
    /// Full GEO_ID, or GEO_ID prefix when `wildcard` is set.
    pub geo_id: String,
    pub wildcard: bool,
}

impl AreaSpec {
    pub fn matches(&self, geo_id: &str) -> bool {
        if self.wildcard {
            geo_id.starts_with(&self.geo_id)
        } else {
            geo_id == self.geo_id
        }
    }

    /// Key prefix of the contiguous block of rows to fetch for this spec.
    pub fn fetch_prefix(&self) -> String {
        let p = self.level.geo_prefix();
        let digits = &self.geo_id[p.len()..];
        let n = digits.len().min(self.level.group_len());
        format!("{p}{}", &digits[..n])
    }
}

impl fmt::Display for AreaSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.geo_id, if self.wildcard { "*" } else { "" })
    }
}

/// Parse one specification such as `tract:17031010100`, `zcta:606*`,
/// `county:17031` or a raw GEO_ID like `1400000US17031010100`.
pub fn parse_spec(input: &str) -> Result<AreaSpec, String> {
    let s = input.trim();
    if let Some(idx) = s.find("US")
        && s[..idx].len() == 7
        && !s.contains(':')
    {
        let prefix = &s[..idx + 2];
        let level = [
            Level::State,
            Level::County,
            Level::CountySubdivision,
            Level::Place,
            Level::Tract,
            Level::BlockGroup,
            Level::Zcta,
        ]
        .into_iter()
        .find(|l| l.geo_prefix() == prefix)
        .ok_or_else(|| format!("{input}: unsupported summary level {prefix}"))?;
        return build(input, level, &s[idx + 2..]);
    }
    let (kind, code) = s
        .split_once(':')
        .ok_or_else(|| format!("{input}: expected TYPE:CODE, for example tract:17031010100"))?;
    let level = Level::from_name(kind.trim()).ok_or_else(|| {
        format!(
            "{input}: unknown geography type '{kind}' (use state, county, cousub, place, tract, bg or zcta)"
        )
    })?;
    build(input, level, code.trim())
}

fn build(input: &str, level: Level, code: &str) -> Result<AreaSpec, String> {
    let (digits, wildcard) = match code.strip_suffix('*') {
        Some(d) => (d, true),
        None => (code, false),
    };
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("{input}: code must contain only digits"));
    }
    let want = level.code_len();
    if wildcard {
        if digits.len() >= want {
            return Err(format!(
                "{input}: a wildcard needs fewer than {want} digits for a {}",
                level.name()
            ));
        }
        if level == Level::State {
            return Err(format!("{input}: use state:SS without a wildcard"));
        }
    } else if digits.len() != want {
        return Err(format!(
            "{input}: a {} code has {want} digits, got {}",
            level.name(),
            digits.len()
        ));
    }
    Ok(AreaSpec {
        level,
        geo_id: format!("{}{digits}", level.geo_prefix()),
        wildcard,
    })
}

/// Parse an areas file: one spec per line or separated by commas or
/// whitespace; `#` starts a comment.
pub fn parse_list(text: &str) -> Result<Vec<AreaSpec>, String> {
    let mut out = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        for tok in line.split(|c: char| c == ',' || c.is_whitespace()) {
            if !tok.is_empty() {
                out.push(parse_spec(tok)?);
            }
        }
    }
    Ok(out)
}

/// Distinct fetch prefixes, dropping any prefix covered by a shorter one.
pub fn fetch_prefixes(specs: &[AreaSpec]) -> Vec<String> {
    let mut all: Vec<String> = specs.iter().map(AreaSpec::fetch_prefix).collect();
    all.sort();
    all.dedup();
    let mut out: Vec<String> = Vec::new();
    for p in all {
        if !out.iter().any(|q| p.starts_with(q.as_str())) {
            out.push(p);
        }
    }
    out
}

/// Specs that matched none of `geos`, including wildcards that match nothing.
pub fn unmatched<'a>(
    specs: &'a [AreaSpec],
    geos: &std::collections::BTreeSet<String>,
) -> Vec<&'a AreaSpec> {
    specs
        .iter()
        .filter(|s| !geos.iter().any(|g| s.matches(g)))
        .collect()
}

/// Warnings about specs that would double-count people.
pub fn overlap_warnings(specs: &[AreaSpec]) -> Vec<String> {
    let mut warnings = Vec::new();
    let mut distinct: Vec<Level> = specs.iter().map(|s| s.level).collect();
    distinct.sort_by_key(|l| l.geo_prefix());
    distinct.dedup();
    if distinct.len() > 1 {
        let names: Vec<&str> = distinct.iter().map(|l| l.name()).collect();
        warnings.push(format!(
            "the list mixes geography types ({}); people may be counted twice if the areas overlap",
            names.join(", ")
        ));
    }
    for (i, a) in specs.iter().enumerate() {
        for b in &specs[i + 1..] {
            if a.level == b.level && (a.matches(&b.geo_id) || b.matches(&a.geo_id)) {
                warnings.push(format!(
                    "{a} and {b} overlap; matching rows are counted once"
                ));
            }
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typed_codes() {
        let s = parse_spec("tract:17031010100").unwrap();
        assert_eq!(s.geo_id, "1400000US17031010100");
        assert!(!s.wildcard);
        assert_eq!(s.fetch_prefix(), "1400000US17031");
        let z = parse_spec("ZIP:60601").unwrap();
        assert_eq!(z.geo_id, "860Z200US60601");
        assert_eq!(z.fetch_prefix(), "860Z200US606");
        assert_eq!(
            parse_spec("county:17031").unwrap().fetch_prefix(),
            "0500000US17"
        );
        assert_eq!(parse_spec("state:17").unwrap().fetch_prefix(), "0400000US");
        assert_eq!(
            parse_spec("bg:170310101001").unwrap().geo_id,
            "1500000US170310101001"
        );
        assert_eq!(
            parse_spec("place:1714000").unwrap().geo_id,
            "1600000US1714000"
        );
    }

    #[test]
    fn parses_wildcards() {
        let s = parse_spec("tract:17031*").unwrap();
        assert!(s.wildcard);
        assert_eq!(s.geo_id, "1400000US17031");
        assert!(s.matches("1400000US17031010100"));
        assert!(!s.matches("1400000US17043010100"));
        // A wildcard shorter than the group fetches just its own prefix.
        assert_eq!(
            parse_spec("tract:17*").unwrap().fetch_prefix(),
            "1400000US17"
        );
    }

    #[test]
    fn parses_raw_geo_ids() {
        let s = parse_spec("1400000US17031010100").unwrap();
        assert_eq!(s.level, Level::Tract);
        let z = parse_spec("860Z200US60601").unwrap();
        assert_eq!(z.level, Level::Zcta);
        assert!(parse_spec("9990000US1").is_err());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_spec("tract:1703101010").is_err());
        assert!(parse_spec("tract:17031010100*").is_err());
        assert!(parse_spec("county:17a31").is_err());
        assert!(parse_spec("neighborhood:12").is_err());
        assert!(parse_spec("17031010100").is_err());
        assert!(parse_spec("state:1*").is_err());
    }

    #[test]
    fn list_with_comments_and_commas() {
        let l = parse_list(
            "# my area\ntract:17031010100, tract:17031010201\n\nzcta:60601 # downtown\n",
        )
        .unwrap();
        assert_eq!(l.len(), 3);
    }

    #[test]
    fn list_with_byte_order_mark() {
        // Notepad and Excel save "UTF-8" text with a leading BOM.
        let l = parse_list("\u{feff}tract:17031010100\r\ntract:17031010201\r\n").unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].geo_id, "1400000US17031010100");
    }

    #[test]
    fn unmatched_reports_wildcards_too() {
        let l =
            parse_list("tract:17031010100 tract:17301* tract:17031* tract:17031999999").unwrap();
        let geos: std::collections::BTreeSet<String> =
            ["1400000US17031010100".to_string()].into_iter().collect();
        let missing: Vec<String> = unmatched(&l, &geos).iter().map(|s| s.to_string()).collect();
        assert_eq!(missing, vec!["1400000US17301*", "1400000US17031999999"]);
    }

    #[test]
    fn prefixes_are_deduplicated() {
        let l =
            parse_list("tract:17031010100 tract:17031010201 tract:17043840000 tract:17*").unwrap();
        assert_eq!(fetch_prefixes(&l), vec!["1400000US17".to_string()]);
        let l = parse_list("tract:17031010100 tract:17031010201 tract:17043840000").unwrap();
        assert_eq!(
            fetch_prefixes(&l),
            vec!["1400000US17031".to_string(), "1400000US17043".to_string()]
        );
    }

    #[test]
    fn warns_on_mixed_and_overlapping() {
        let l = parse_list("county:17031 tract:17043840000").unwrap();
        assert_eq!(overlap_warnings(&l).len(), 1);
        let l = parse_list("tract:17031* tract:17031010100").unwrap();
        assert_eq!(overlap_warnings(&l).len(), 1);
        let l = parse_list("tract:17031010100 tract:17031010201").unwrap();
        assert!(overlap_warnings(&l).is_empty());
    }
}
