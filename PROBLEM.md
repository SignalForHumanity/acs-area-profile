---
slug: acs-area-profile
title: CLI that combines Census ACS estimates for a nonprofit's multi-tract or multi-ZIP service area, with correct margins of error
verdict: build
---

## Problem

Grant applications, community needs assessments and CDBG applications ask
for numbers about a *service area*: "What share of people in the area you
serve live below poverty? How many households lack a car? What share of
residents have no health insurance?" A small nonprofit's service area is
almost never a single Census geography. It is a handful of ZIP codes, a
group of tracts that make up a neighborhood, or three counties.

data.census.gov shows one geography at a time and will not combine them.
So people copy each tract into a spreadsheet and then make the classic
mistakes: they average percentages across tracts (the Texas GLO CDBG
guidance warns explicitly that "percentages shall not be averaged across
multiple geographies"), they drop margins of error, or they give up and
quote the county figure, which hides exactly the concentrated need the
grant is about.

Sources of the need:

- r/datasets, "How do I combine data from multiple census tracts into one
  estimate that reflects a large neighborhood?"
  https://www.reddit.com/r/datasets/comments/w3sb2u/ (answer:
  "data.census.gov won't combine estimates for you").
- r/gis, "ACS and Census Data - # of people in Tract": collecting
  demographics per ZIP and per tract "to use in applying for grants for a
  non-profit that serves disadvantaged neighborhoods".
  https://www.reddit.com/r/gis/comments/kfnotz/
- Texas GLO, "Using Census Data and Surveys" (CDBG grant administration):
  https://www.glo.texas.gov/sites/default/files/resources/cdr/documents/grant-administration/grant-implementation/infrastructure-forms/app-using-census-data-and-surveys_11-20-2018.pdf
- The Census Bureau runs recurring webinars just for grant writers
  ("Using Census Bureau Data for Grant Writing",
  https://www.census.gov/data/academy/webinars/2022/back-to-data-basics-series/using-census-data-for-grant-writing.html)
  and on "Calculating Margins of Error the ACS Way", because this is where
  people get stuck.

## Who benefits

Grant writers and program staff at small nonprofits, food pantries, free
clinics, tenant and neighborhood groups, small-town staff writing CDBG
applications, and the volunteer "data person" who helps them (a board
member, a Code for America brigade volunteer, a university service-learning
student). They find it the way they find other free tools: a link in a
grant-writing or civic-tech forum, a library data guide, or a search for
"combine census tracts margin of error". They run one command with the list
of tracts, ZIPs (ZCTAs) or counties they serve and paste the result into the
application.

## Existing solutions

- **data.census.gov** (https://data.census.gov): free, authoritative, but one
  geography at a time; no aggregation, no derived MOEs.
- **Census Data API** (https://api.census.gov): as of 2026 every request
  without a key is redirected to `missing_key.html`. A key is free, but it is
  another sign-up step, and the API still returns per-geography rows that
  must be combined by hand.
- **Census Reporter** (https://censusreporter.org): excellent single-place
  profiles. Custom aggregation exists only for 2020 decennial counts, not
  ACS topics like poverty, insurance or SNAP.
- **MCDC ACS Profiles** (https://mcdc.missouri.edu/applications/acs/profiles/):
  free, shows up to four areas side by side; does not combine them. MCDC
  CAPS aggregates only circles around a point.
- **SparkMap Community Needs Assessment** (https://sparkmap.org/pricing/):
  the closest fit, but "select multiple counties at a time with a paid
  SparkMap Subscription" and ZIP-level custom areas need the Premium Annual
  plan.
- **PolicyMap, Social Explorer, SimplyAnalytics, Esri Community Analyst /
  ACS Summarization app**: paid or need an ArcGIS Online organization.
- **tidycensus** (R, https://walker-data.com/tidycensus/articles/margins-of-error.html)
  with `moe_sum`/`moe_prop`, and **cwi** (CT Data Haven): correct, free, but
  need R programming skills and an API key.
- **Spreadsheets**: what people actually do; slow and error-prone (averaged
  percentages, missing MOEs).
- GitHub and crates.io: only general Census API clients
  (`bamcensus-acs`) and one-off analysis notebooks; nothing that produces a
  combined service-area profile.

## Why build anything

The free tools do not combine geographies; the tools that do cost a
subscription or need R plus an API key. No free tool turns "these 14 tracts"
into one table of standard grant indicators with Census-approved MOE
approximations and a reliability flag. The data itself is free and keyless:
the Census Bureau publishes table-based ACS summary files on www2.census.gov,
sorted by geography ID and served with HTTP range support, so a small tool
can fetch only the rows it needs.

## Smallest useful intervention

One command, `acs-area-profile`, that takes a list of geographies
(tracts, block groups, counties, places, county subdivisions, ZCTAs, or
"all tracts in county X"), fetches the matching rows from the ACS 5-year
table-based summary files (byte-range requests, no key; or from local
copies of the files for offline use), and prints one combined profile of
about 25 standard indicators: population, age, race/ethnicity, poverty
(100 %, 185 %, 200 % of the poverty line), child poverty, disability,
uninsured, SNAP, limited-English households, unemployment, no high-school
diploma, veterans, households without a vehicle, renter cost burden, and an
interpolated median household income. Each indicator has its estimate, MOE
(Census Bureau approximation formulas, including the zero-estimate rule),
coefficient of variation and a plain reliability label. Optional CSV output.

## Success criterion

- Unit tests reproduce the Census Bureau's MOE formulas for sums,
  proportions (including the fallback to the ratio formula) and the
  zero-estimate rule, checked by hand.
- The range-search reader finds exactly the requested rows in a synthetic
  sorted file at any chunk size, including first and last lines.
- A real run for a group of tracts takes under a minute on a home
  connection and transfers a few megabytes, not the gigabyte of full files.
- A volunteer goes from a list of tract or ZIP codes to a pasteable table
  with one command.

## Maintenance

No server and no key. Each December the Census Bureau releases a new 5-year
file; users pass `--year`. What could break it: the Bureau changing the
summary-file URL layout or the file format (it changed once, in 2021, to the
current table-based format), or renumbering table cells (the tool checks
column headers and fails clearly when a cell is missing). Indicator
definitions are a short table in one source file, so updating them is a
small edit.

## Decision

Build. The need is sourced and recurring, the free tools stop at one
geography, and the tools that combine geographies are paid or require R and
an API key. A single binary that reads the Census Bureau's own keyless files
and applies the Bureau's own MOE formulas fills exactly that gap.

## Also considered

- ranked-choice-board-election-tally (tally RCV/STV ballots from Google Forms for clubs and co-ops): RCV123, rankedvote.co guides, OpaVote and RCTab already do it for free.
- resource-directory-link-check (find dead websites in a community resource guide CSV): generic link checkers such as lychee already accept a file of URLs.
