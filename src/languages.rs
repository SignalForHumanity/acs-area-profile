//! Limited English proficiency (LEP) by language for the combined area,
//! from ACS table C16001, with a check against a language-access threshold
//! such as the "5% or 1,000 persons, whichever is less" safe harbor used in
//! Title VI language assistance plans.

use crate::output;
use crate::profile::{Cell, Data, Indicator, Kind, Row, Value};
use crate::stats::Estimate;

pub const TABLE: &str = "C16001";
const UNIVERSE: &str = "Population 5 years and over";

/// C16001 language groups and the line of their "speak English less than
/// 'very well'" cell (ACS 5-year table shells, 2016 and later).
pub const GROUPS: [(&str, &str, u16); 12] = [
    ("lep_spanish", "Spanish", 5),
    ("lep_french", "French, Haitian, or Cajun", 8),
    ("lep_german", "German or other West Germanic", 11),
    ("lep_slavic", "Russian, Polish, or other Slavic", 14),
    ("lep_other_indo_european", "Other Indo-European", 17),
    ("lep_korean", "Korean", 20),
    ("lep_chinese", "Chinese (incl. Mandarin, Cantonese)", 23),
    ("lep_vietnamese", "Vietnamese", 26),
    ("lep_tagalog", "Tagalog (incl. Filipino)", 29),
    ("lep_other_asian_pi", "Other Asian and Pacific Island", 32),
    ("lep_arabic", "Arabic", 35),
    ("lep_other", "Other and unspecified languages", 38),
];

/// Groups that bundle many languages: meeting a threshold here does not
/// mean any single language does.
pub fn is_mixed_group(id: &str) -> bool {
    matches!(
        id,
        "lep_french"
            | "lep_german"
            | "lep_slavic"
            | "lep_other_indo_european"
            | "lep_other_asian_pi"
            | "lep_other"
    )
}

fn cell(line: u16) -> Cell {
    Cell {
        table: TABLE,
        line,
        negative: false,
    }
}

fn total() -> Vec<Cell> {
    vec![cell(1)]
}

/// Indicators: population 5+, all LEP persons, then each language group.
pub fn indicators() -> Vec<Indicator> {
    let mut v = vec![
        Indicator {
            id: "pop_5_plus",
            label: "Population 5 years and over",
            universe: UNIVERSE,
            kind: Kind::Count(total()),
        },
        Indicator {
            id: "lep_total",
            label: "Speak English less than \"very well\" (all languages)",
            universe: UNIVERSE,
            kind: Kind::Percent {
                num: GROUPS.iter().map(|g| cell(g.2)).collect(),
                den: total(),
            },
        },
    ];
    v.extend(GROUPS.iter().map(|&(id, label, line)| Indicator {
        id,
        label,
        universe: UNIVERSE,
        kind: Kind::Percent {
            num: vec![cell(line)],
            den: total(),
        },
    }));
    v
}

/// A threshold that a language group meets if its LEP count reaches
/// `count` OR its share of the population reaches `percent`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threshold {
    pub percent: f64,
    pub count: f64,
}

impl Default for Threshold {
    fn default() -> Self {
        Threshold {
            percent: 5.0,
            count: 1000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Meets the threshold even at the low end of the 90% margin.
    Meets,
    /// The estimate meets it, but the low end of the margin does not.
    MeetsWithinMoe,
    /// The estimate falls short, but the high end of the margin meets it.
    PossiblyWithinMoe,
    No,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Meets => "yes",
            Verdict::MeetsWithinMoe => "yes, but within the margin of error",
            Verdict::PossiblyWithinMoe => "possibly (within the margin of error)",
            Verdict::No => "no",
        }
    }
}

/// Check one group's count and share against the threshold, at the
/// estimate and at both ends of its 90% margin of error.
pub fn verdict(count: Estimate, share: Estimate, t: Threshold) -> Verdict {
    // Small tolerance so a share exactly on the line is not lost to
    // floating-point error (0.29 * 100 = 28.999999999999996).
    let meets = |c: f64, p: f64| c >= t.count || p * 100.0 >= t.percent - 1e-9;
    let mid = meets(count.value, share.value);
    let low = meets(count.value - count.moe, share.value - share.moe);
    let high = meets(count.value + count.moe, share.value + share.moe);
    match (low, mid, high) {
        (true, _, _) => Verdict::Meets,
        (false, true, _) => Verdict::MeetsWithinMoe,
        (false, false, true) => Verdict::PossiblyWithinMoe,
        _ => Verdict::No,
    }
}

/// Computed rows: the first two in fixed order, the language groups sorted
/// by LEP count, largest first. Each row carries its threshold verdict
/// (`None` for the totals and unavailable rows).
pub fn compute(data: &Data, t: Threshold) -> Vec<(Row, Option<Verdict>)> {
    let rows = crate::profile::compute(data, &indicators());
    let mut out: Vec<(Row, Option<Verdict>)> = Vec::new();
    let mut groups = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        if i < 2 {
            out.push((row, None));
            continue;
        }
        let v = match &row.value {
            Value::Percent {
                pct: Some(p), num, ..
            } => Some(verdict(*num, *p, t)),
            _ => None,
        };
        groups.push((row, v));
    }
    let key = |r: &Row| match &r.value {
        Value::Percent { num, .. } => num.value,
        _ => -1.0,
    };
    groups.sort_by(|a, b| key(&b.0).total_cmp(&key(&a.0)));
    out.extend(groups);
    out
}

fn pct_str(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

/// Plain-text section: the table plus the list of groups at or near the
/// threshold.
pub fn text(rows: &[(Row, Option<Verdict>)], t: Threshold) -> String {
    let plain: Vec<Row> = rows.iter().map(|(r, _)| r.clone()).collect();
    let mut out = String::from(
        "Limited English proficiency by language (people 5+ who speak English less than \"very well\")\n\n",
    );
    out.push_str(&output::text(&plain));
    out.push('\n');
    out.push_str(&format!(
        "Language groups at {}% or {} LEP persons, whichever is less:\n",
        pct_str(t.percent),
        output::thousands(t.count)
    ));
    let mut any = false;
    let mut unavailable = None;
    for (r, v) in rows {
        if let Value::Unavailable(why) = &r.value {
            unavailable.get_or_insert(why);
        }
        let (
            Some(v),
            Value::Percent {
                pct: Some(p), num, ..
            },
        ) = (v, &r.value)
        else {
            continue;
        };
        if *v == Verdict::No {
            continue;
        }
        any = true;
        let mixed = if is_mixed_group(r.id) {
            " [group of several languages]"
        } else {
            ""
        };
        out.push_str(&format!(
            "  {:<36} {:>9} ({:.1}%)  {}{mixed}\n",
            r.label,
            output::thousands(num.value),
            p.value * 100.0,
            v.label()
        ));
    }
    if let Some(why) = unavailable {
        out.push_str(&format!(
            "  not available for this area ({why}); this is not a finding that no group qualifies\n"
        ));
    } else if !any {
        out.push_str("  none\n");
    }
    out.push_str(
        "\nC16001 groups languages. A group marked [group of several languages] can meet the\n\
         threshold without any single language in it doing so; check table B16001 (counties\n\
         and larger places only) or local data before deciding what to translate.\n",
    );
    out
}

/// CSV rows in the same 13 columns as the main profile, without a header.
/// The threshold verdict goes in the `note` column.
pub fn csv_rows(rows: &[(Row, Option<Verdict>)]) -> String {
    let plain: Vec<Row> = rows.iter().map(|(r, _)| r.clone()).collect();
    let body = output::csv(&plain);
    let mut out = String::new();
    for (line, (_, v)) in body.lines().skip(1).zip(rows) {
        out.push_str(line);
        if let Some(v) = v {
            out.push_str(&output::csv_field(&format!("threshold: {}", v.label())));
        }
        out.push('\n');
    }
    out
}

/// Parse `--lep-threshold PERCENT,COUNT`, e.g. `5,1000`.
pub fn parse_threshold(s: &str) -> Result<Threshold, String> {
    let bad = || format!("bad --lep-threshold {s:?}; expected PERCENT,COUNT such as 5,1000");
    let (p, c) = s.split_once(',').ok_or_else(bad)?;
    let percent: f64 = p.trim().trim_end_matches('%').parse().map_err(|_| bad())?;
    let count: f64 = c.trim().replace('_', "").parse().map_err(|_| bad())?;
    if !(0.0..=100.0).contains(&percent) || count < 0.0 || !count.is_finite() {
        return Err(bad());
    }
    Ok(Threshold { percent, count })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn est(value: f64, moe: f64) -> Estimate {
        Estimate { value, moe }
    }

    fn data(rows: &[(&str, [f64; 38])]) -> Data {
        let mut header = String::from("GEO_ID");
        for l in 1..=38 {
            header.push_str(&format!("|C16001_E{l:03}|C16001_M{l:03}"));
        }
        let lines: Vec<String> = rows
            .iter()
            .map(|(geo, vals)| {
                let mut s = geo.to_string();
                for v in vals {
                    s.push_str(&format!("|{v}|{}", if *v == 0.0 { 12.0 } else { 20.0 }));
                }
                s
            })
            .collect();
        let mut d = Data::default();
        d.add_table(TABLE, &header, &lines, &|_| true).unwrap();
        d
    }

    #[test]
    fn group_lines_match_table_shell() {
        // Every group header is line n-2, "very well" n-1, "less than" n.
        for (i, g) in GROUPS.iter().enumerate() {
            assert_eq!(g.2, 5 + 3 * i as u16, "{}", g.0);
        }
        assert_eq!(GROUPS.last().unwrap().2, 38);
    }

    #[test]
    fn verdict_cases() {
        let t = Threshold::default();
        // 1,500 people, well clear of 1,000.
        assert_eq!(
            verdict(est(1500.0, 200.0), est(0.02, 0.003), t),
            Verdict::Meets
        );
        // Meets by share alone.
        assert_eq!(
            verdict(est(300.0, 40.0), est(0.08, 0.01), t),
            Verdict::Meets
        );
        // 1,050 ± 120: estimate meets, low end 930 does not; share 2%.
        assert_eq!(
            verdict(est(1050.0, 120.0), est(0.02, 0.002), t),
            Verdict::MeetsWithinMoe
        );
        // 4.5% ± 1 pt, 200 people: high end 5.5% meets.
        assert_eq!(
            verdict(est(200.0, 50.0), est(0.045, 0.01), t),
            Verdict::PossiblyWithinMoe
        );
        assert_eq!(verdict(est(100.0, 20.0), est(0.01, 0.002), t), Verdict::No);
        // Exactly on the line counts as meeting.
        assert_eq!(verdict(est(1000.0, 0.0), est(0.01, 0.0), t), Verdict::Meets);
    }

    #[test]
    fn combines_and_sorts_groups() {
        let mut a = [0.0; 38];
        a[0] = 10_000.0; // total 5+
        a[4] = 600.0; // Spanish LEP
        a[22] = 50.0; // Chinese LEP
        a[34] = 300.0; // Arabic LEP
        let mut b = a;
        b[0] = 5_000.0;
        b[4] = 500.0;
        b[34] = 100.0;
        let d = data(&[("1400000US01001000100", a), ("1400000US01001000200", b)]);
        let rows = compute(&d, Threshold::default());
        assert_eq!(rows.len(), 14);
        assert_eq!(rows[0].0.id, "pop_5_plus");
        match &rows[0].0.value {
            Value::Count(e) => assert_eq!(e.value, 15_000.0),
            v => panic!("{v:?}"),
        }
        assert_eq!(rows[1].0.id, "lep_total");
        match &rows[1].0.value {
            Value::Percent { num, den, .. } => {
                assert_eq!(num.value, 1600.0);
                assert_eq!(den.value, 15_000.0);
            }
            v => panic!("{v:?}"),
        }
        // Sorted: Spanish 1,100, Arabic 400, Chinese 100, then zeros.
        assert_eq!(rows[2].0.id, "lep_spanish");
        assert_eq!(rows[3].0.id, "lep_arabic");
        assert_eq!(rows[4].0.id, "lep_chinese");
        // Spanish 1,100 meets by count (MOE sqrt(20^2+20^2) = 28).
        assert_eq!(rows[2].1, Some(Verdict::Meets));
        assert_eq!(rows[3].1, Some(Verdict::No));
        let t = text(&rows, Threshold::default());
        assert!(t.contains("Spanish"));
        assert!(t.contains("1,100 (7.3%)  yes"), "{t}");
        assert!(!t.contains("Arabic                                     400"));
        let c = csv_rows(&rows);
        let sp = c.lines().find(|l| l.starts_with("lep_spanish,")).unwrap();
        assert!(sp.ends_with(",threshold: yes"), "{sp}");
        let pop = c.lines().next().unwrap();
        assert!(pop.starts_with("pop_5_plus,"));
        assert!(!pop.contains("threshold"));
    }

    #[test]
    fn custom_threshold_and_mixed_group_note() {
        let mut a = [0.0; 38];
        a[0] = 2_000.0;
        a[37] = 60.0; // Other and unspecified, 3%
        let d = data(&[("1400000US01001000100", a)]);
        let t = parse_threshold("2,500").unwrap();
        let rows = compute(&d, t);
        let txt = text(&rows, t);
        assert!(txt.contains("at 2% or 500 LEP persons"), "{txt}");
        assert!(txt.contains("[group of several languages]"), "{txt}");
        let none = text(&compute(&d, Threshold::default()), Threshold::default());
        assert!(none.contains("  none\n"), "{none}");
    }

    /// "French, Haitian, or Cajun" bundles Haitian Creole with French and
    /// Cajun; translating into French does not serve Haitian Creole speakers.
    #[test]
    fn french_haitian_cajun_is_a_mixed_group() {
        assert!(is_mixed_group("lep_french"));
        for id in ["lep_spanish", "lep_korean", "lep_vietnamese", "lep_arabic"] {
            assert!(!is_mixed_group(id), "{id}");
        }
    }

    /// When C16001 is unavailable (e.g. the area includes a block group),
    /// the summary must not say that no group meets the threshold.
    #[test]
    fn unavailable_groups_are_not_reported_as_none() {
        let mut a = [0.0; 38];
        a[0] = 2_000.0;
        let mut d = data(&[("1400000US01001000100", a)]);
        // A block group present in another table but absent from C16001.
        d.add_table(
            "B01001",
            "GEO_ID|B01001_E001|B01001_M001",
            &[
                "1400000US01001000100|2100|50".to_string(),
                "1500000US010010001001|800|40".to_string(),
            ],
            &|_| true,
        )
        .unwrap();
        let rows = compute(&d, Threshold::default());
        let txt = text(&rows, Threshold::default());
        assert!(!txt.contains("  none\n"), "{txt}");
        assert!(txt.contains("not available"), "{txt}");
    }

    /// A share exactly on the threshold meets it even when floating point
    /// puts p * 100 a hair below (0.29 * 100 = 28.999999999999996).
    #[test]
    fn exact_percent_boundary_with_float_error() {
        let t = parse_threshold("29,100000").unwrap();
        assert_eq!(verdict(est(29.0, 0.0), est(0.29, 0.0), t), Verdict::Meets);
    }

    #[test]
    fn parses_thresholds() {
        assert_eq!(
            parse_threshold("5,1000").unwrap(),
            Threshold {
                percent: 5.0,
                count: 1000.0
            }
        );
        assert_eq!(parse_threshold("10%, 500").unwrap().percent, 10.0);
        assert!(parse_threshold("5").is_err());
        assert!(parse_threshold("abc,1000").is_err());
        assert!(parse_threshold("150,1000").is_err());
        assert!(parse_threshold("5,-1").is_err());
    }
}
