//! acs-area-profile: combine American Community Survey 5-year estimates for
//! a service area made of several Census geographies, with margins of error.

mod area;
mod languages;
mod output;
mod profile;
mod source;
mod stats;

use area::AreaSpec;
use source::{ByteSource, FileSource, HttpSource, SearchConfig};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const DEFAULT_YEAR: u16 = 2024;
const DEFAULT_BASE: &str = "https://www2.census.gov/programs-surveys/acs/summary_file";

const HELP: &str = "\
acs-area-profile: combine Census ACS 5-year estimates for a service area

USAGE:
    acs-area-profile [OPTIONS] AREA...

AREA is TYPE:CODE, using Census FIPS codes:
    tract:17031010100      census tract (11 digits: state, county, tract)
    tract:17031*           every tract in county 17031
    bg:170310101001        block group (12 digits)
    county:17031           county (5 digits)
    place:1714000          city, town or CDP (7 digits)
    cousub:1703114000      county subdivision / township (10 digits)
    zcta:60601             ZIP Code Tabulation Area (5 digits)
    state:17               state
A raw GEO_ID such as 1400000US17031010100 also works.

OPTIONS:
    -f, --areas-file FILE  read areas from FILE (one per line, # comments)
    -y, --year YEAR        last year of the 5-year period (default 2024)
    -d, --data-dir DIR     read acsdt5yYEAR-TABLE.dat files from DIR
                           instead of fetching byte ranges from census.gov
        --csv FILE         also write the profile as CSV (- for stdout)
        --list             list the matched GEO_IDs
        --languages        also show people who speak English less than
                           \"very well\" by language group (table C16001),
                           checked against a language-access threshold
        --lep-threshold P,N  threshold for --languages: a group qualifies at
                           P percent or N persons, whichever is less
                           (default 5,1000)
        --base-url URL     summary-file base URL (default census.gov)
    -h, --help             show this help
    -V, --version          show version

EXAMPLES:
    acs-area-profile tract:17031010100 tract:17031010201 tract:17031010202
    acs-area-profile zcta:60621 zcta:60636 --csv area.csv
    acs-area-profile -f service-area.txt --year 2023
    acs-area-profile -f service-area.txt --languages
";

#[derive(Debug, Default)]
struct Options {
    specs: Vec<AreaSpec>,
    year: Option<u16>,
    data_dir: Option<PathBuf>,
    csv: Option<String>,
    list: bool,
    languages: bool,
    lep_threshold: Option<languages::Threshold>,
    base_url: Option<String>,
    help: bool,
    version: bool,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut o = Options::default();
    let mut i = 0;
    let value = |i: &mut usize, name: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i)
            .cloned()
            .ok_or_else(|| format!("{name} needs a value"))
    };
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" => o.help = true,
            "-V" | "--version" => o.version = true,
            "--list" => o.list = true,
            "--languages" => o.languages = true,
            "--lep-threshold" => {
                o.lep_threshold = Some(languages::parse_threshold(&value(&mut i, a)?)?);
                o.languages = true;
            }
            "-y" | "--year" => {
                let v = value(&mut i, a)?;
                o.year = Some(v.parse().map_err(|_| format!("bad year: {v}"))?);
            }
            "-d" | "--data-dir" => o.data_dir = Some(PathBuf::from(value(&mut i, a)?)),
            "--csv" => o.csv = Some(value(&mut i, a)?),
            "--base-url" => o.base_url = Some(value(&mut i, a)?),
            "-f" | "--areas-file" => {
                let path = value(&mut i, a)?;
                let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
                o.specs.extend(area::parse_list(&text)?);
            }
            _ if a.starts_with('-') && a.len() > 1 => return Err(format!("unknown option {a}")),
            _ => o.specs.push(area::parse_spec(a)?),
        }
        i += 1;
    }
    Ok(o)
}

fn table_file(year: u16, table: &str) -> String {
    format!("acsdt5y{year}-{}.dat", table.to_ascii_lowercase())
}

fn run(o: Options) -> Result<(), String> {
    let year = o.year.unwrap_or(DEFAULT_YEAR);
    if !(2021..=2100).contains(&year) {
        return Err("table-based summary files exist for 2021 and later".into());
    }
    if o.specs.is_empty() {
        return Err("no areas given; see --help".into());
    }
    for w in area::overlap_warnings(&o.specs) {
        eprintln!("warning: {w}");
    }
    let inds = profile::indicators();
    let mut tables = profile::required_tables(&inds);
    if o.languages && !tables.contains(&languages::TABLE) {
        tables.push(languages::TABLE);
    }
    let prefixes = area::fetch_prefixes(&o.specs);
    let base = o
        .base_url
        .as_deref()
        .unwrap_or(DEFAULT_BASE)
        .trim_end_matches('/');
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(concat!("acs-area-profile/", env!("CARGO_PKG_VERSION")))
        .build();
    let cfg = SearchConfig::default();
    let specs = &o.specs;
    let keep = |g: &str| specs.iter().any(|s| s.matches(g));

    let mut data = profile::Data::default();
    for (n, table) in tables.iter().enumerate() {
        let file = table_file(year, table);
        eprintln!("[{}/{}] reading {file}", n + 1, tables.len());
        let mut src: Box<dyn ByteSource> = match &o.data_dir {
            Some(dir) => Box::new(FileSource::open(dir.join(&file))?),
            None => Box::new(HttpSource::new(
                agent.clone(),
                format!("{base}/{year}/table-based-SF/data/5YRData/{file}"),
            )),
        };
        let ex = source::extract(src.as_mut(), &prefixes, &cfg)?;
        data.add_table(table, &ex.header, &ex.lines, &keep)?;
    }

    // Report what matched, and anything requested but absent.
    let first = data.geos(tables[0]);
    if first.is_empty() {
        return Err(
            "none of the requested geographies were found; check the codes and the year".into(),
        );
    }
    for s in area::unmatched(specs, &first) {
        eprintln!("warning: {s} not found in the {year} files");
    }
    for t in &tables[1..] {
        if data.geos(t) != first {
            eprintln!(
                "warning: table {t} covers a different set of geographies than {}",
                tables[0]
            );
        }
    }

    let rows = profile::compute(&data, &inds);
    println!(
        "ACS {}-{year} 5-year estimates, combined for {} geographies",
        year - 4,
        first.len()
    );
    if o.list {
        for g in &first {
            println!("  {g}");
        }
    }
    println!();
    print!("{}", output::text(&rows));
    println!();
    println!(
        "MOEs are 90% margins approximated with Census Bureau formulas for derived estimates.\n\
         Reliability: CV under 12% high, 12-40% medium, over 40% low. Source: U.S. Census Bureau,\n\
         American Community Survey {}-{year} 5-year table-based summary file.",
        year - 4
    );
    let threshold = o.lep_threshold.unwrap_or_default();
    let lang_rows = o.languages.then(|| languages::compute(&data, threshold));
    if let Some(lr) = &lang_rows {
        println!();
        print!("{}", languages::text(lr, threshold));
    }
    if let Some(path) = &o.csv {
        let mut text = output::csv(&rows);
        if let Some(lr) = &lang_rows {
            text.push_str(&languages::csv_rows(lr));
        }
        if path == "-" {
            print!("{text}");
        } else {
            std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))?;
            eprintln!("wrote {path}");
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_args(&args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if opts.help {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if opts.version {
        println!("acs-area-profile {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match run(opts) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_options() {
        let o = parse_args(&args(
            "tract:17031010100 -y 2023 --csv out.csv --list zcta:60601",
        ))
        .unwrap();
        assert_eq!(o.specs.len(), 2);
        assert_eq!(o.year, Some(2023));
        assert_eq!(o.csv.as_deref(), Some("out.csv"));
        assert!(o.list);
        assert!(!o.languages);
        let o = parse_args(&args("tract:17031010100 --languages")).unwrap();
        assert!(o.languages);
        assert_eq!(o.lep_threshold, None);
        assert!(parse_args(&args("tract:17031010100 --lep-threshold 5")).is_err());
    }

    #[test]
    fn rejects_bad_options() {
        assert!(parse_args(&args("--bogus")).is_err());
        assert!(parse_args(&args("--year")).is_err());
        assert!(parse_args(&args("--year abc")).is_err());
        assert!(parse_args(&args("tract:1")).is_err());
    }

    #[test]
    fn table_file_names() {
        assert_eq!(table_file(2024, "C17002"), "acsdt5y2024-c17002.dat");
    }

    /// Write fixture table files for three tracts: totals 1000, every
    /// other cell 10, all MOEs 5.
    fn write_fixtures(dir: &std::path::Path, tables: &[&str]) {
        std::fs::create_dir_all(dir).unwrap();
        for &table in tables {
            let lines = match table {
                "B01001" => 49,
                "B01003" => 1,
                "B03002" => 21,
                "B15003" => 25,
                "B19001" => 17,
                "B21001" => 39,
                "B22003" => 7,
                "B23025" => 7,
                "B25044" => 15,
                "B25070" => 11,
                "B27010" => 66,
                "C16001" => 38,
                "C16002" => 14,
                "C17002" => 8,
                "C18130" => 22,
                other => panic!("unexpected table {other}"),
            };
            let mut text = String::from("GEO_ID");
            for l in 1..=lines {
                text.push_str(&format!("|{table}_E{l:03}|{table}_M{l:03}"));
            }
            text.push('\n');
            for tract in ["17031000100", "17031000200", "17031000300"] {
                text.push_str(&format!("1400000US{tract}"));
                for l in 1..=lines {
                    let v = if l == 1 { 1000 } else { 10 };
                    text.push_str(&format!("|{v}|5"));
                }
                text.push('\n');
            }
            std::fs::write(dir.join(table_file(2024, table)), text).unwrap();
        }
    }

    /// End to end against local fixture files: every required table, three
    /// tracts, one of which is not requested.
    #[test]
    fn end_to_end_with_data_dir() {
        let dir = std::env::temp_dir().join(format!("acs-area-profile-e2e-{}", std::process::id()));
        write_fixtures(&dir, &profile::required_tables(&profile::indicators()));
        let o = parse_args(&[
            "tract:17031000100".into(),
            "tract:17031000200".into(),
            "--data-dir".into(),
            dir.display().to_string(),
            "--csv".into(),
            dir.join("out.csv").display().to_string(),
        ])
        .unwrap();
        run(o).unwrap();
        let csv = std::fs::read_to_string(dir.join("out.csv")).unwrap();
        // Two tracts of 1000 people.
        assert!(csv.contains("population,Total population,Total population,2000,7,count"));
        // Poverty: lines 2-3, 10 each, per tract -> 40 of 2000 = 2%.
        let pov = csv.lines().find(|l| l.starts_with("poverty_100,")).unwrap();
        assert!(pov.contains(",2.00,"), "{pov}");
        assert!(pov.contains(",40,10,2000,7,"), "{pov}");
        // Without --languages the CSV is unchanged: no language rows.
        assert!(!csv.contains("lep_"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// --languages adds C16001 and appends language rows to the CSV.
    #[test]
    fn end_to_end_languages() {
        let dir =
            std::env::temp_dir().join(format!("acs-area-profile-lang-{}", std::process::id()));
        let mut tables = profile::required_tables(&profile::indicators());
        tables.push("C16001");
        write_fixtures(&dir, &tables);
        let o = parse_args(&[
            "tract:17031000100".into(),
            "tract:17031000200".into(),
            "--data-dir".into(),
            dir.display().to_string(),
            "--lep-threshold".into(),
            "1,20".into(),
            "--csv".into(),
            dir.join("out.csv").display().to_string(),
        ])
        .unwrap();
        assert!(o.languages);
        run(o).unwrap();
        let csv = std::fs::read_to_string(dir.join("out.csv")).unwrap();
        assert!(csv.contains("population,Total population,Total population,2000,7,count"));
        // 12 groups x 10 LEP persons x 2 tracts = 240 of 2000.
        let total = csv.lines().find(|l| l.starts_with("lep_total,")).unwrap();
        assert!(total.contains(",12.00,"), "{total}");
        // Each group: 20 persons, 1% -> meets 1%/20 at the estimate only.
        let sp = csv.lines().find(|l| l.starts_with("lep_spanish,")).unwrap();
        assert!(
            sp.ends_with(",threshold: yes but within the margin of error")
                || sp.ends_with(",\"threshold: yes, but within the margin of error\""),
            "{sp}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
