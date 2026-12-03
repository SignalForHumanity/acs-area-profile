//! Text and CSV rendering of a profile.

use crate::profile::{Row, Value};
use crate::stats::{self, Median};

/// Format a number with thousands separators.
pub fn thousands(v: f64) -> String {
    let n = v.round() as i64;
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn cells(row: &Row) -> (String, String, String) {
    match &row.value {
        Value::Count(e) => (
            thousands(e.value),
            format!("±{}", thousands(e.moe)),
            String::new(),
        ),
        Value::Percent {
            pct: Some(p),
            num,
            den,
        } => (
            format!("{:.1}%", p.value * 100.0),
            format!("±{:.1} pts", p.moe * 100.0),
            format!("{} of {}", thousands(num.value), thousands(den.value)),
        ),
        Value::Percent { pct: None, .. } => {
            ("n/a".into(), String::new(), "universe is zero".into())
        }
        Value::Median(Median::Value(v)) => (
            format!("${}", thousands(*v)),
            String::new(),
            "approximate, no MOE".into(),
        ),
        Value::Median(Median::AtLeast(v)) => (
            format!("≥ ${}", thousands(*v)),
            String::new(),
            "approximate, no MOE".into(),
        ),
        Value::Median(Median::NoData) => ("n/a".into(), String::new(), "no households".into()),
        Value::Unavailable(why) => ("n/a".into(), String::new(), why.clone()),
    }
}

/// Render the profile as an aligned plain-text table.
pub fn text(rows: &[Row]) -> String {
    let mut table: Vec<[String; 6]> = vec![[
        "Indicator".into(),
        "Estimate".into(),
        "MOE (90%)".into(),
        "CV".into(),
        "Reliability".into(),
        "Count".into(),
    ]];
    for r in rows {
        let (est, moe, note) = cells(r);
        let cv = r.cv();
        table.push([
            r.label.to_string(),
            est,
            moe,
            cv.map(|c| format!("{c:.0}%")).unwrap_or_default(),
            match r.value {
                Value::Count(_) | Value::Percent { pct: Some(_), .. } => {
                    stats::reliability(cv).to_string()
                }
                _ => String::new(),
            },
            note,
        ]);
    }
    let mut widths = [0usize; 6];
    for row in &table {
        for (w, c) in widths.iter_mut().zip(row) {
            *w = (*w).max(c.chars().count());
        }
    }
    let mut out = String::new();
    for row in &table {
        let mut line = String::new();
        for (i, c) in row.iter().enumerate() {
            let pad = widths[i] - c.chars().count();
            if i == 0 || i == 5 {
                line.push_str(c);
                if i != 5 {
                    line.push_str(&" ".repeat(pad));
                }
            } else {
                line.push_str(&" ".repeat(pad));
                line.push_str(c);
            }
            if i != 5 {
                line.push_str("  ");
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

pub(crate) fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.4}")
    }
}

/// Render the profile as CSV with machine-readable numbers.
pub fn csv(rows: &[Row]) -> String {
    let mut out = String::from(
        "id,indicator,universe,estimate,moe,unit,cv_percent,reliability,numerator,numerator_moe,denominator,denominator_moe,note\n",
    );
    for r in rows {
        let cv = r.cv();
        let rel = stats::reliability(cv);
        let cvs = cv.map(|c| format!("{c:.1}")).unwrap_or_default();
        let fields: Vec<String> = match &r.value {
            Value::Count(e) => vec![
                num(e.value),
                num(e.moe.round()),
                "count".into(),
                cvs,
                rel.into(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            Value::Percent {
                pct,
                num: n,
                den: d,
            } => {
                let (e, m) = pct
                    .map(|p| {
                        (
                            format!("{:.2}", p.value * 100.0),
                            format!("{:.2}", p.moe * 100.0),
                        )
                    })
                    .unwrap_or_default();
                vec![
                    e,
                    m,
                    "percent".into(),
                    cvs,
                    if pct.is_some() {
                        rel.into()
                    } else {
                        String::new()
                    },
                    num(n.value),
                    num(n.moe.round()),
                    num(d.value),
                    num(d.moe.round()),
                    String::new(),
                ]
            }
            Value::Median(m) => {
                let (e, note) = match m {
                    Median::Value(v) => (format!("{v:.0}"), "interpolated from B19001; no MOE"),
                    Median::AtLeast(v) => (format!("{v:.0}"), "at least this value (top bracket)"),
                    Median::NoData => (String::new(), "no households"),
                };
                vec![
                    e,
                    String::new(),
                    "dollars".into(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    note.into(),
                ]
            }
            Value::Unavailable(why) => {
                let mut v = vec![String::new(); 9];
                v.push(why.clone());
                v
            }
        };
        let mut line = vec![csv_field(r.id), csv_field(r.label), csv_field(r.universe)];
        line.extend(fields.iter().map(|f| csv_field(f)));
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Estimate;

    fn rows() -> Vec<Row> {
        vec![
            Row {
                id: "population",
                label: "Total population",
                universe: "Total population",
                value: Value::Count(Estimate {
                    value: 12345.0,
                    moe: 210.4,
                }),
            },
            Row {
                id: "poverty_100",
                label: "Below 100% of poverty level",
                universe: "Population, poverty determined",
                value: Value::Percent {
                    pct: Some(Estimate {
                        value: 0.125,
                        moe: 0.0213,
                    }),
                    num: Estimate {
                        value: 500.0,
                        moe: 72.0,
                    },
                    den: Estimate {
                        value: 4000.0,
                        moe: 223.6,
                    },
                },
            },
            Row {
                id: "median_hh_income",
                label: "Median household income (interpolated)",
                universe: "Households",
                value: Value::Median(Median::Value(55_000.0)),
            },
            Row {
                id: "snap",
                label: "SNAP",
                universe: "Households",
                value: Value::Unavailable("B22003_002 not available, for x".into()),
            },
        ]
    }

    #[test]
    fn thousands_separators() {
        assert_eq!(thousands(0.0), "0");
        assert_eq!(thousands(999.4), "999");
        assert_eq!(thousands(1000.0), "1,000");
        assert_eq!(thousands(1234567.0), "1,234,567");
        assert_eq!(thousands(-4500.0), "-4,500");
    }

    #[test]
    fn text_table_contents() {
        let t = text(&rows());
        assert!(t.contains("12,345"));
        assert!(t.contains("±210"));
        assert!(t.contains("12.5%"));
        assert!(t.contains("±2.1 pts"));
        assert!(t.contains("500 of 4,000"));
        assert!(t.contains("$55,000"));
        assert!(t.lines().next().unwrap().starts_with("Indicator"));
    }

    #[test]
    fn csv_contents() {
        let c = csv(&rows());
        let lines: Vec<&str> = c.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(
            lines[1],
            "population,Total population,Total population,12345,210,count,1.0,high,,,,,"
        );
        assert!(lines[2].starts_with("poverty_100,Below 100% of poverty level,\"Population, poverty determined\",12.50,2.13,percent,"));
        assert!(lines[2].ends_with(",500,72,4000,224,"));
        assert!(lines[4].ends_with("\"B22003_002 not available, for x\""));
        for l in &lines {
            // 13 columns once quoted commas are ignored.
            let mut n = 1;
            let mut q = false;
            for ch in l.chars() {
                match ch {
                    '"' => q = !q,
                    ',' if !q => n += 1,
                    _ => {}
                }
            }
            assert_eq!(n, 13, "{l}");
        }
    }
}
