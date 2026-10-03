//! Indicator definitions and the combined service-area profile.

use crate::stats::{self, Component, Estimate, Median};
use std::collections::{BTreeMap, BTreeSet};

/// A reference to one table cell, e.g. `C17002_002`, with a sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub table: &'static str,
    pub line: u16,
    pub negative: bool,
}

fn cells(table: &'static str, lines: &[u16]) -> Vec<Cell> {
    lines
        .iter()
        .map(|&line| Cell {
            table,
            line,
            negative: false,
        })
        .collect()
}

fn range(table: &'static str, from: u16, to: u16) -> Vec<Cell> {
    cells(table, &(from..=to).collect::<Vec<_>>())
}

fn minus(mut v: Vec<Cell>, table: &'static str, line: u16) -> Vec<Cell> {
    v.push(Cell {
        table,
        line,
        negative: true,
    });
    v
}

fn join(a: Vec<Cell>, b: Vec<Cell>) -> Vec<Cell> {
    a.into_iter().chain(b).collect()
}

#[derive(Debug, Clone)]
pub enum Kind {
    Count(Vec<Cell>),
    Percent {
        num: Vec<Cell>,
        den: Vec<Cell>,
    },
    /// Median household income interpolated from B19001.
    MedianIncome,
}

#[derive(Debug, Clone)]
pub struct Indicator {
    pub id: &'static str,
    pub label: &'static str,
    pub universe: &'static str,
    pub kind: Kind,
}

/// Lower bounds of the B19001 household income brackets (lines 2-17).
pub const INCOME_BOUNDS: [f64; 16] = [
    0.0, 10_000.0, 15_000.0, 20_000.0, 25_000.0, 30_000.0, 35_000.0, 40_000.0, 45_000.0, 50_000.0,
    60_000.0, 75_000.0, 100_000.0, 125_000.0, 150_000.0, 200_000.0,
];

/// The standard indicators. Cell numbers follow the ACS 5-year table shells.
pub fn indicators() -> Vec<Indicator> {
    use Kind::*;
    let pct = |id, label, universe, num, den| Indicator {
        id,
        label,
        universe,
        kind: Percent { num, den },
    };
    let pop = "Total population";
    let pov = "Population for whom poverty status is determined";
    let cni = "Civilian noninstitutionalized population";
    let hh = "Households";
    vec![
        Indicator {
            id: "population",
            label: "Total population",
            universe: pop,
            kind: Count(cells("B01003", &[1])),
        },
        Indicator {
            id: "households",
            label: "Households",
            universe: hh,
            kind: Count(cells("B19001", &[1])),
        },
        pct(
            "under_18",
            "Under 18 years",
            pop,
            join(range("B01001", 3, 6), range("B01001", 27, 30)),
            cells("B01001", &[1]),
        ),
        pct(
            "age_65_plus",
            "65 years and over",
            pop,
            join(range("B01001", 20, 25), range("B01001", 44, 49)),
            cells("B01001", &[1]),
        ),
        pct(
            "hispanic",
            "Hispanic or Latino (any race)",
            pop,
            cells("B03002", &[12]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_white",
            "White alone, not Hispanic",
            pop,
            cells("B03002", &[3]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_black",
            "Black alone, not Hispanic",
            pop,
            cells("B03002", &[4]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_aian",
            "American Indian/Alaska Native alone, not Hispanic",
            pop,
            cells("B03002", &[5]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_asian",
            "Asian alone, not Hispanic",
            pop,
            cells("B03002", &[6]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_nhpi",
            "Native Hawaiian/Pacific Islander alone, not Hispanic",
            pop,
            cells("B03002", &[7]),
            cells("B03002", &[1]),
        ),
        pct(
            "nh_other_multi",
            "Other race or two or more races, not Hispanic",
            pop,
            cells("B03002", &[8, 9]),
            cells("B03002", &[1]),
        ),
        pct(
            "poverty_100",
            "Below 100% of poverty level",
            pov,
            range("C17002", 2, 3),
            cells("C17002", &[1]),
        ),
        pct(
            "poverty_185",
            "Below 185% of poverty level",
            pov,
            range("C17002", 2, 6),
            cells("C17002", &[1]),
        ),
        pct(
            "poverty_200",
            "Below 200% of poverty level",
            pov,
            range("C17002", 2, 7),
            cells("C17002", &[1]),
        ),
        pct(
            "child_poverty",
            "Children under 18 below poverty level",
            "Civilian noninstitutionalized children under 18 (poverty determined)",
            cells("C18130", &[4, 7]),
            cells("C18130", &[2]),
        ),
        pct(
            "disability",
            "With a disability",
            "Civilian noninstitutionalized population (poverty determined)",
            cells("C18130", &[3, 10, 17]),
            cells("C18130", &[1]),
        ),
        pct(
            "uninsured",
            "No health insurance coverage",
            cni,
            cells("B27010", &[17, 33, 50, 66]),
            cells("B27010", &[1]),
        ),
        pct(
            "uninsured_under_19",
            "Under 19 with no health insurance",
            "Civilian noninstitutionalized population under 19",
            cells("B27010", &[17]),
            cells("B27010", &[2]),
        ),
        pct(
            "snap",
            "Households receiving SNAP (food stamps)",
            hh,
            cells("B22003", &[2]),
            cells("B22003", &[1]),
        ),
        pct(
            "limited_english",
            "Limited English speaking households",
            hh,
            cells("C16002", &[4, 7, 10, 13]),
            cells("C16002", &[1]),
        ),
        pct(
            "unemployment",
            "Unemployment rate",
            "Civilian labor force",
            cells("B23025", &[5]),
            cells("B23025", &[3]),
        ),
        pct(
            "no_hs_diploma",
            "Adults 25+ without a high school diploma",
            "Population 25 years and over",
            range("B15003", 2, 16),
            cells("B15003", &[1]),
        ),
        pct(
            "veterans",
            "Veterans",
            "Civilian population 18 years and over",
            cells("B21001", &[2]),
            cells("B21001", &[1]),
        ),
        pct(
            "no_vehicle",
            "Households with no vehicle",
            "Occupied housing units",
            cells("B25044", &[3, 10]),
            cells("B25044", &[1]),
        ),
        pct(
            "rent_burden_30",
            "Renters paying 30% or more of income for rent",
            "Renter households (rent burden computed)",
            range("B25070", 7, 10),
            minus(cells("B25070", &[1]), "B25070", 11),
        ),
        pct(
            "rent_burden_50",
            "Renters paying 50% or more of income for rent",
            "Renter households (rent burden computed)",
            cells("B25070", &[10]),
            minus(cells("B25070", &[1]), "B25070", 11),
        ),
        Indicator {
            id: "median_hh_income",
            label: "Median household income (interpolated)",
            universe: hh,
            kind: MedianIncome,
        },
    ]
}

/// Every table the indicators need, sorted.
pub fn required_tables(inds: &[Indicator]) -> Vec<&'static str> {
    let mut set = BTreeSet::new();
    for ind in inds {
        match &ind.kind {
            Kind::Count(c) => set.extend(c.iter().map(|c| c.table)),
            Kind::Percent { num, den } => set.extend(num.iter().chain(den).map(|c| c.table)),
            Kind::MedianIncome => {
                set.insert("B19001");
            }
        }
    }
    set.into_iter().collect()
}

/// Parsed rows: table -> geo_id -> (cell line -> component). A missing
/// estimate (special code) is stored as `None`.
#[derive(Debug, Default)]
pub struct Data {
    pub tables: BTreeMap<String, BTreeMap<String, BTreeMap<u16, Option<Component>>>>,
}

/// Interpret a published estimate. Negative values are special codes
/// meaning "not available".
fn parse_estimate(s: &str) -> Option<f64> {
    let v: f64 = s.trim().parse().ok()?;
    if v < 0.0 { None } else { Some(v) }
}

/// Interpret a published MOE. `-555555555` means the estimate is
/// controlled and has no sampling error; other negative codes mean the MOE
/// is not available.
fn parse_moe(s: &str) -> Option<f64> {
    let v: f64 = s.trim().parse().ok()?;
    if v == -555_555_555.0 {
        Some(0.0)
    } else if v < 0.0 {
        None
    } else {
        Some(v)
    }
}

impl Data {
    /// Add lines from one table file. `keep` selects which GEO_IDs to store.
    pub fn add_table(
        &mut self,
        table: &str,
        header: &str,
        lines: &[String],
        keep: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let cols: Vec<&str> = header.split('|').collect();
        let upper = table.to_ascii_uppercase();
        let mut est_idx: BTreeMap<u16, usize> = BTreeMap::new();
        let mut moe_idx: BTreeMap<u16, usize> = BTreeMap::new();
        for (i, c) in cols.iter().enumerate() {
            let Some(rest) = c.trim().strip_prefix(&format!("{upper}_")) else {
                continue;
            };
            let (kind, num) = rest.split_at(1.min(rest.len()));
            let Ok(n) = num.parse::<u16>() else { continue };
            match kind {
                "E" => est_idx.insert(n, i),
                "M" => moe_idx.insert(n, i),
                _ => None,
            };
        }
        if est_idx.is_empty() {
            return Err(format!("{table}: header has no {upper}_Ennn columns"));
        }
        let entry = self.tables.entry(upper.clone()).or_default();
        for line in lines {
            let fields: Vec<&str> = line.split('|').collect();
            let geo = fields[0].trim();
            if !keep(geo) {
                continue;
            }
            let mut row = BTreeMap::new();
            for (&n, &ei) in &est_idx {
                let est = fields.get(ei).and_then(|s| parse_estimate(s));
                let moe = moe_idx
                    .get(&n)
                    .and_then(|&mi| fields.get(mi))
                    .and_then(|s| parse_moe(s));
                let comp = match (est, moe) {
                    (Some(estimate), Some(moe)) => Some(Component { estimate, moe }),
                    _ => None,
                };
                row.insert(n, comp);
            }
            entry.insert(geo.to_string(), row);
        }
        Ok(())
    }

    /// GEO_IDs present in a table.
    pub fn geos(&self, table: &str) -> BTreeSet<String> {
        self.tables
            .get(table)
            .map(|t| t.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Combine the given cells over every geography found in any loaded
    /// table. A table that lacks one of them (for example C18130 is not
    /// published for block groups) is an error, so an indicator is never
    /// silently computed over only part of the area.
    fn combine(&self, cells: &[Cell]) -> Result<Estimate, String> {
        let all: BTreeSet<&String> = self.tables.values().flat_map(|t| t.keys()).collect();
        let mut parts = Vec::new();
        for cell in cells {
            let table = self
                .tables
                .get(cell.table)
                .ok_or_else(|| format!("table {} not loaded", cell.table))?;
            for geo in &all {
                let row = table
                    .get(*geo)
                    .ok_or_else(|| format!("{} is not published for {geo}", cell.table))?;
                let comp = row
                    .get(&cell.line)
                    .ok_or_else(|| format!("{}_{:03} missing from file", cell.table, cell.line))?
                    .ok_or_else(|| {
                        format!("{}_{:03} not available for {geo}", cell.table, cell.line)
                    })?;
                parts.push((comp, if cell.negative { -1.0 } else { 1.0 }));
            }
        }
        if parts.is_empty() {
            return Err("no geographies found".into());
        }
        Ok(stats::aggregate(&parts))
    }
}

/// One computed line of the profile.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: &'static str,
    pub label: &'static str,
    pub universe: &'static str,
    pub value: Value,
}

#[derive(Debug, Clone)]
pub enum Value {
    Count(Estimate),
    Percent {
        pct: Option<Estimate>,
        num: Estimate,
        den: Estimate,
    },
    Median(Median),
    Unavailable(String),
}

impl Row {
    pub fn cv(&self) -> Option<f64> {
        match &self.value {
            Value::Count(e) => stats::cv_percent(*e),
            Value::Percent { pct: Some(p), .. } => stats::cv_percent(*p),
            _ => None,
        }
    }
}

pub fn compute(data: &Data, inds: &[Indicator]) -> Vec<Row> {
    inds.iter()
        .map(|ind| {
            let value = match &ind.kind {
                Kind::Count(c) => data
                    .combine(c)
                    .map(Value::Count)
                    .unwrap_or_else(Value::Unavailable),
                Kind::Percent { num, den } => match (data.combine(num), data.combine(den)) {
                    (Ok(n), Ok(d)) => Value::Percent {
                        pct: stats::proportion(n, d),
                        num: n,
                        den: d,
                    },
                    (Err(e), _) | (_, Err(e)) => Value::Unavailable(e),
                },
                Kind::MedianIncome => {
                    let bins: Result<Vec<f64>, String> = (2..=17)
                        .map(|l| data.combine(&cells("B19001", &[l])).map(|e| e.value))
                        .collect();
                    match bins {
                        Ok(b) => Value::Median(stats::interpolated_median(&INCOME_BOUNDS, &b)),
                        Err(e) => Value::Unavailable(e),
                    }
                }
            };
            Row {
                id: ind.id,
                label: ind.label,
                universe: ind.universe,
                value,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keep_all(_: &str) -> bool {
        true
    }

    #[test]
    fn every_indicator_cell_is_in_a_known_table() {
        let inds = indicators();
        let tables = required_tables(&inds);
        assert_eq!(
            tables,
            vec![
                "B01001", "B01003", "B03002", "B15003", "B19001", "B21001", "B22003", "B23025",
                "B25044", "B25070", "B27010", "C16002", "C17002", "C18130"
            ]
        );
        let mut ids: Vec<_> = inds.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), inds.len());
    }

    #[test]
    fn parses_special_codes() {
        assert_eq!(parse_estimate("-666666666"), None);
        assert_eq!(parse_estimate("12"), Some(12.0));
        assert_eq!(parse_moe("-555555555"), Some(0.0));
        assert_eq!(parse_moe("-222222222"), None);
        assert_eq!(parse_moe(""), None);
    }

    fn poverty_data() -> Data {
        let header = "GEO_ID|C17002_E001|C17002_M001|C17002_E002|C17002_M002|C17002_E003|C17002_M003|C17002_E004|C17002_M004|C17002_E005|C17002_M005|C17002_E006|C17002_M006|C17002_E007|C17002_M007|C17002_E008|C17002_M008";
        let lines = vec![
            "1400000US17031000100|1000|100|100|30|100|40|50|20|50|20|100|30|50|20|550|90"
                .to_string(),
            "1400000US17031000200|3000|200|0|11|300|50|0|17|200|40|100|30|100|30|2300|150"
                .to_string(),
            "1400000US17031000300|9|9|9|9|0|9|0|9|0|9|0|9|0|9|0|9".to_string(),
        ];
        let mut d = Data::default();
        d.add_table("c17002", header, &lines, &|g| !g.ends_with("300"))
            .unwrap();
        d
    }

    #[test]
    fn combines_poverty_across_tracts() {
        let d = poverty_data();
        assert_eq!(d.geos("C17002").len(), 2);
        let inds: Vec<_> = indicators()
            .into_iter()
            .filter(|i| i.id == "poverty_100")
            .collect();
        let rows = compute(&d, &inds);
        let Value::Percent { pct, num, den } = &rows[0].value else {
            panic!("expected percent");
        };
        // Numerator: 100 + 100 + 0 + 300 = 500. Zero cell (MOE 11) is the
        // only zero, so it is kept: sqrt(30^2 + 40^2 + 11^2 + 50^2).
        assert_eq!(num.value, 500.0);
        assert!((num.moe - (900.0f64 + 1600.0 + 121.0 + 2500.0).sqrt()).abs() < 1e-9);
        assert_eq!(den.value, 4000.0);
        assert!((den.moe - (10000.0f64 + 40000.0).sqrt()).abs() < 1e-9);
        let p = pct.unwrap();
        assert!((p.value - 0.125).abs() < 1e-12);
        let expect = (num.moe * num.moe - 0.125f64.powi(2) * den.moe * den.moe).sqrt() / 4000.0;
        assert!((p.moe - expect).abs() < 1e-12);
    }

    #[test]
    fn missing_estimate_makes_indicator_unavailable() {
        let header = "GEO_ID|B01003_E001|B01003_M001";
        let mut d = Data::default();
        d.add_table(
            "B01003",
            header,
            &["0500000US01001|-666666666|-222222222".to_string()],
            &keep_all,
        )
        .unwrap();
        let inds: Vec<_> = indicators()
            .into_iter()
            .filter(|i| i.id == "population")
            .collect();
        assert!(matches!(compute(&d, &inds)[0].value, Value::Unavailable(_)));
    }

    #[test]
    fn controlled_moe_is_zero() {
        let header = "GEO_ID|B01003_E001|B01003_M001";
        let mut d = Data::default();
        d.add_table(
            "B01003",
            header,
            &[
                "0500000US01001|5000|-555555555".to_string(),
                "0500000US01003|7000|-555555555".to_string(),
            ],
            &keep_all,
        )
        .unwrap();
        let inds: Vec<_> = indicators()
            .into_iter()
            .filter(|i| i.id == "population")
            .collect();
        let rows = compute(&d, &inds);
        let Value::Count(e) = rows[0].value else {
            panic!()
        };
        assert_eq!(
            e,
            Estimate {
                value: 12000.0,
                moe: 0.0
            }
        );
    }

    #[test]
    fn median_income_from_bins() {
        let mut header = String::from("GEO_ID");
        let mut line = String::from("1400000US17031000100");
        // 100 households, all in the $50,000-$59,999 bracket (line 11).
        for l in 1..=17u16 {
            header.push_str(&format!("|B19001_E{l:03}|B19001_M{l:03}"));
            let v = match l {
                1 | 11 => 100,
                _ => 0,
            };
            line.push_str(&format!("|{v}|10"));
        }
        let mut d = Data::default();
        d.add_table("B19001", &header, &[line], &keep_all).unwrap();
        let inds: Vec<_> = indicators()
            .into_iter()
            .filter(|i| i.id == "median_hh_income")
            .collect();
        let rows = compute(&d, &inds);
        assert!(matches!(rows[0].value, Value::Median(Median::Value(v)) if v == 55_000.0));
    }

    /// Block groups are missing from some tables (C18130, B22003). When an
    /// area mixes tracts and block groups, an indicator must not silently
    /// be computed over only the tracts.
    #[test]
    fn table_missing_a_geography_makes_indicator_unavailable() {
        let mut d = Data::default();
        d.add_table(
            "B01003",
            "GEO_ID|B01003_E001|B01003_M001",
            &[
                "1400000US17031000100|1000|50".to_string(),
                "1500000US170310002001|800|60".to_string(),
            ],
            &keep_all,
        )
        .unwrap();
        d.add_table(
            "B22003",
            "GEO_ID|B22003_E001|B22003_M001|B22003_E002|B22003_M002",
            &["1400000US17031000100|400|20|100|15".to_string()],
            &keep_all,
        )
        .unwrap();
        let inds: Vec<_> = indicators()
            .into_iter()
            .filter(|i| i.id == "snap" || i.id == "population")
            .collect();
        let rows = compute(&d, &inds);
        assert!(matches!(rows[0].value, Value::Count(e) if e.value == 1800.0));
        match &rows[1].value {
            Value::Unavailable(why) => assert!(why.contains("1500000US170310002001"), "{why}"),
            other => panic!("expected unavailable, got {other:?}"),
        }
    }

    #[test]
    fn header_without_table_columns_is_an_error() {
        let mut d = Data::default();
        assert!(
            d.add_table("B01003", "GEO_ID|X_E001", &[], &keep_all)
                .is_err()
        );
    }
}
