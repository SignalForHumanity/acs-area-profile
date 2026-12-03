# acs-area-profile

Combine U.S. Census American Community Survey (ACS) 5-year estimates for a
**service area made of several Census geographies** (a group of tracts, a
few ZIP codes, three counties) into one table of standard grant and
needs-assessment indicators, with margins of error done the Census Bureau
way.

Repository: https://github.com/SignalForHumanity/acs-area-profile ·
Why this exists: [PROBLEM.md](PROBLEM.md)

## The problem

Grant applications and community needs assessments ask about *your service
area*: what share of people live below poverty, how many households get
SNAP, how many lack health insurance or a car. A small nonprofit's service
area is rarely one Census geography. data.census.gov shows one geography at
a time and will not combine them, so people paste tract figures into a
spreadsheet, average the percentages (wrong), drop the margins of error, or
fall back on the county figure. The same gap hits language access plans:
Title VI programs, housing finance agencies and state language-access laws
ask how many people in *the area you serve* speak English less than "very
well", by language, and whether any language group reaches a threshold such
as 5 % or 1,000 people. The Justice Department's free LEP.gov Language Map
App, which many plans relied on for that number, has been offline since
July 2025. Tools that do combine areas (SparkMap custom
areas, PolicyMap, Social Explorer) need a paid subscription; the free route
(tidycensus) needs R and an API key.

## Who it is for

Grant writers, program staff, small-town staff writing CDBG applications,
tenant and neighborhood groups, and the volunteer "data person" helping
them. You need the FIPS codes of your tracts, ZCTAs or counties (see
"Finding your codes" below) and the ability to run one command.

## Install

Build from source with Rust 1.88 or newer (no prebuilt binaries are
published yet):

```sh
cargo install --git https://github.com/SignalForHumanity/acs-area-profile
```

## Usage

```sh
acs-area-profile tract:17031670100 tract:17031670200 tract:17031670300 tract:17031670400
```

```
ACS 2020-2024 5-year estimates, combined for 4 geographies

Indicator                                 Estimate  MOE (90%)   CV  Reliability  Count
Total population                             5,336       ±689   8%         high
Below 100% of poverty level                  34.3%   ±8.8 pts  16%       medium  1,828 of 5,328
Below 185% of poverty level                  56.8%  ±11.3 pts  12%       medium  3,026 of 5,328
Children under 18 below poverty level        39.5%  ±17.4 pts  27%       medium  507 of 1,284
No health insurance coverage                 18.1%   ±4.2 pts  14%       medium  965 of 5,336
Households receiving SNAP (food stamps)      50.4%   ±7.6 pts   9%         high  947 of 1,880
Households with no vehicle                   31.8%   ±9.6 pts  18%       medium  598 of 1,880
Median household income (interpolated)     $41,493                               approximate, no MOE
...
```

Area types (Census FIPS codes):

| Spec | Meaning |
|---|---|
| `tract:17031010100` | census tract (state 2 + county 3 + tract 6 digits) |
| `tract:17031*` | every tract in county 17031 |
| `bg:170310101001` | block group (12 digits) |
| `county:17031` | county (5 digits) |
| `place:1714000` | city, town or CDP (7 digits) |
| `cousub:1703114000` | county subdivision / township (10 digits) |
| `zcta:60621` | ZIP Code Tabulation Area |
| `state:17` | state |
| `1400000US17031010100` | raw GEO_ID as shown on data.census.gov |

Options:

- `-f, --areas-file FILE`: read areas from a file, one per line, `#` comments.
- `-y, --year YEAR`: last year of the 5-year period (default 2024, i.e.
  2020-2024). Table-based files exist for 2021 and later.
- `--csv FILE`: also write the profile as CSV (`-` for stdout), with
  numerators, denominators and their MOEs.
- `--list`: list the matched GEO_IDs.
- `-d, --data-dir DIR`: read already-downloaded `acsdt5yYEAR-TABLE.dat`
  files from `DIR` (fully offline).
- `--base-url URL`: summary-file base URL (default
  `https://www2.census.gov/programs-surveys/acs/summary_file`), for a mirror.

- `--languages`: also print people aged 5+ who speak English less than
  "very well" (limited English proficient, LEP) for each of the 12
  language groups in table C16001, largest first, and which groups reach a
  language-access threshold (see below). With `--csv`, these rows are
  appended to the CSV with ids starting `lep_`, the verdict in the `note`
  column. Without `--languages` the output is exactly as before.
- `--lep-threshold P,N`: the threshold for `--languages` (implies it): a
  group qualifies at `P` percent of the population 5+ **or** `N` persons,
  whichever is less. Default `5,1000`, the "safe harbor" figure in the
  federal LEP guidance that many Title VI language assistance plans still
  use. Use your own program's rule, e.g. `--lep-threshold 5,500`.

### Language groups and thresholds (`--languages`)

```sh
acs-area-profile -f service-area.txt --languages
```

```
Language groups at 5% or 1,000 LEP persons, whichever is less:
  Spanish                                    467 (9.4%)  yes, but within the margin of error
```

Each group gets one of four verdicts, using its 90 % margin of error:

| Verdict | Meaning |
|---|---|
| `yes` | meets the threshold even at the low end of the margin |
| `yes, but within the margin of error` | the estimate meets it, the low end does not |
| `possibly (within the margin of error)` | the estimate falls short, the high end meets it |
| `no` | not listed in the text; shown in the CSV |

If C16001 is not available for part of the area (for example a block
group), the text says so instead of listing groups.

Things to know before deciding what to translate:

- C16001 groups languages. "Spanish", "Korean", "Vietnamese", "Arabic",
  "Tagalog" and "Chinese" are single languages (or one written language);
  "French, Haitian, or Cajun" (French and Haitian Creole are different
  languages), "Other Indo-European", "Other Asian and Pacific Island",
  "German or other West Germanic", "Russian, Polish, or other Slavic" and
  "Other and unspecified" bundle several, and are marked as such. A group can meet a
  threshold without any one language in it doing so. Table B16001 splits
  them into about 40 languages but is published only for counties, large
  places and states (look it up on data.census.gov).
- The denominator is everyone 5 and over who lives in the area. If the
  people you serve are a narrower group (riders, tenants, patients), adjust
  with your own data; that is what the four-factor analysis is for.
- Thresholds come from guidance that has been changing since Executive
  Order 14224 (March 2025). The tool reports numbers against the threshold
  you give it; it does not tell you what the law requires of you.

### Indicators

Population and households; under 18 and 65+; Hispanic or Latino and
non-Hispanic race groups; below 100 %, 185 % and 200 % of the poverty line;
children below poverty; disability; no health insurance (all ages and under
19); SNAP households; limited-English households; unemployment rate; adults
25+ without a high-school diploma; veterans; households with no vehicle;
renters paying 30 %+ and 50 %+ of income for rent; median household income.
The table cells behind each one are listed in `src/profile.rs`.

### How the numbers are combined

- Counts are added across geographies. Percentages are recomputed from the
  summed numerator and denominator, never averaged.
- MOEs use the Census Bureau's approximation formulas for derived estimates
  (ACS General Handbook, ch. 8): root-sum-of-squares for sums, the
  proportion formula (falling back to the ratio formula when required), and
  the rule that among zero estimates only the largest MOE is counted.
- CV = (MOE / 1.645) / estimate. Reliability: CV under 12 % high, 12-40 %
  medium, over 40 % low (Esri's published thresholds). Treat "low" figures
  as rough.
- Median household income is interpolated linearly from the B19001 income
  brackets. Medians cannot be added, so this is an approximation and has no
  MOE.

## Data source

U.S. Census Bureau, American Community Survey 5-year **table-based summary
files**, `https://www2.census.gov/programs-surveys/acs/summary_file/YEAR/table-based-SF/data/5YRData/`.
These are public, need no API key, and are sorted by GEO_ID, so the tool
binary-searches them with HTTP range requests and downloads only the block
of rows it needs (typically a few megabytes for a county's tracts, 14 tables (15 with `--languages`),
about 10 seconds). Nothing about you or your area is sent anywhere except
which byte ranges of these public files are read.

## Finding your codes

- data.census.gov: search a tract or ZIP; the GEO_ID (e.g.
  `1400000US17031670100`) can be pasted as-is.
- The Census Geocoder (https://geocoding.geo.census.gov/) returns the tract
  for an address.
- ZIP codes are postal routes, not areas; ZCTAs approximate them. A list of
  your clients' ZIP codes maps to ZCTAs with the same number in most cases.

## Limitations

- ACS 5-year data only (the only ACS product published for tracts and
  block groups). Estimates describe a 5-year period, not a single year.
- Combining geographies from different ACS years is not supported; use one
  `--year`.
- MOEs for combined areas are the Bureau's approximations; exact MOEs need
  variance replicate tables. The approximation can overstate the MOE when
  many small areas are combined.
- Some tables are not published for block groups (C18130 disability and
  child poverty, B22003 SNAP). For any area that includes a block group
  those indicators show `n/a` rather than a figure for part of the area.
- If you mix geography types (say a county and tracts inside it), people
  are counted twice. The tool warns but cannot detect geographic overlap
  between different types.
- `--languages` uses the 12 C16001 language groups, not individual
  languages (see above), and C16001 is not published for block groups.
- Not legal or eligibility advice: programs such as CDBG low/moderate
  income area benefit use HUD's LMISD data, not these ACS tables.

## Development

```sh
cargo test        # no network needed
cargo clippy --all-targets -- -D warnings
```

## License

MIT OR Apache-2.0, at your option.
