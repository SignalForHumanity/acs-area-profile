---
slug: acs-area-profile
title: CLI that combines Census ACS estimates for a multi-tract or multi-ZIP service area, with correct margins of error and LEP counts by language
verdict: revamp
---

This revamp extends the earlier write-up for `acs-area-profile`
(`/ledger/acs-area-profile.md`). Everything in that write-up still holds;
this one adds the language-access need from the leads list.

## Problem

**Original need (unchanged).** Grant applications, community needs
assessments and CDBG applications ask for numbers about a *service area*,
which for a small nonprofit is almost never one Census geography: it is a
handful of tracts or ZIP codes. data.census.gov shows one geography at a
time, so people average percentages across tracts (which the Texas GLO CDBG
guidance forbids), drop margins of error, or quote the county figure.
Sources: r/datasets w3sb2u, r/gis kfnotz, Texas GLO "Using Census Data and
Surveys", Census Bureau grant-writing webinars (all linked in the earlier
write-up).

**New need.** Organizations that receive federal money (transit agencies,
housing providers, cities running CDBG, nonprofits) write Title VI
language assistance plans, and state housing finance agencies and state
language-access laws ask for the same thing. Factor 1 of the "four-factor
analysis" is the number and share of people with limited English
proficiency (LEP, "speak English less than very well") *in the area served*,
by language, compared with a threshold, usually "5 % or 1,000 persons,
whichever is less" for translating vital documents. Two things go wrong:

- When the service area is not a county, county LEP counts don't fit, and
  data.census.gov gives table C16001 one tract at a time. Lead from
  `/leads.md`: LifeWorks' 2026 Title VI plan, "Transit agencies and
  nonprofits whose service area is not a county cannot use county LEP
  counts for the safe-harbor test",
  https://www.lifeworks.org/wp-content/uploads/2026/10/Title-VI-Plan-Language-Assistance-Plan.pdf
  The NCHFA guidance (Feb 2026,
  https://www.nchfa.com/sites/default/files/2026-02/18/NCHFAGuidanceforDevelopingaFourFactorAnalysisandLAP.pdf)
  tells applicants to start from county totals for the 5 % test.
- The free tool many plans used for this, the DOJ Civil Rights Division's
  **LEP.gov Language Map App**, is gone. "To implement Executive Order
  14224 ... the Department of Justice has temporarily suspended the
  operations of lep.gov" (https://www.lep.gov/maps, since July 2025). The
  CMS "Guide to Developing a Language Access Plan" and many state guides
  still point to it.

Plans are still being written: Houston Downtown Management District
(Aug 2026), PPACG (July 2026), Lowell RTA (June 2026, using C16001), Yolo
County Transportation District (Dec 2025). FTA still lists Circular
4702.1B, which asks for a language assistance plan (per
ariananexus.com's Sept 2026 summary), and state laws and funders keep
their own thresholds.

## Who benefits

The original users (grant writers, small-town staff, tenant and
neighborhood groups, the volunteer "data person"), plus the civil-rights or
planning staffer at a small transit agency, housing authority, LIHTC
developer or nonprofit who writes the Title VI or language access plan
without a GIS department or a consultant. They find it through the existing
README, searches like "LEP population by census tract service area" or
"Language Map App replacement", and civic-tech and planning forums. They
add `--languages` to the command they already run on their list of tracts.

## Existing solutions

- **LEP.gov Language Map App** (DOJ): free and built for this, but
  suspended since July 2025 (https://www.lep.gov/maps).
- **data.census.gov, table C16001** (tract level) and the Census
  "Detailed Language Spoken at Home" Excel tables (STP 224): free and
  authoritative, but one geography at a time with no aggregation and no
  derived MOEs. The FHWA "Title VI LEP Data Collection Walkthrough" and the
  MoDOT "LEP Population Data Guide" (https://www.modot.org/media/29533)
  teach exactly this click-and-copy process.
- **B16001** (about 40 single languages): published only for counties,
  large places and states (checked: the 2024 5-year file has no tract
  rows).
- **State GIS layers**, e.g. Washington's "Limited English Proficiency
  Areas" (https://geo.wa.gov/datasets/waseocgis::limited-english-proficiency-areas),
  ADOT's Title VI eMaps and California's language microdata dashboard:
  one state each, a predominant language per tract, and no total for a
  custom area.
- **Census Reporter**: per-geography language tables; custom aggregation
  only for decennial counts, not ACS.
- **Esri Community Analyst, PolicyMap, Social Explorer, SparkMap custom
  areas**: aggregate custom areas, but cost a subscription.
- **tidycensus** (R): can do it with `moe_sum`/`moe_prop`, but needs R and
  an API key.
- **Consultants and language-service vendors**: what larger agencies use;
  paid.
- GitHub (`limited english proficiency census`, `LEP four factor
  analysis`, `language spoken at home C16001`) and crates.io (`census
  language`, `limited english`, `acs census`): nothing that produces LEP by
  language for a combined area; only one-off analysis repos and general
  Census API clients.

## Why build anything

The free tool built for this is offline, and the free remaining sources
work one tract at a time. `acs-area-profile` already does the hard part:
it reads the exact rows from the Census summary files with no API key and
combines them with Census-approved MOE formulas. The LEP-by-language count
is one more table (C16001) through the same pipeline, plus the threshold
check people otherwise do by hand. A separate tool would duplicate all of
that, so the right move is to extend this one.

## Smallest useful intervention

**Existing (kept exactly as it was):** one command combining about 25
standard indicators for a list of tracts, block groups, counties, places,
county subdivisions, ZCTAs or "all tracts in county X", with MOE, CV and a
reliability label, plus optional CSV.

**Added:** a `--languages` flag that also fetches C16001 and prints
population 5+, total LEP persons, and LEP persons for each of the 12
language groups (largest first) with MOE and CV, then lists the groups
that reach the threshold: `yes`, `yes, but within the margin of error` or
`possibly (within the margin of error)`. The groups that bundle several
languages are marked as such. `--lep-threshold P,N` sets the rule
(default 5 % or 1,000). With `--csv` the language rows are appended in the
same 13 columns. Without the flag, output does not change.

## Success criterion

- Original criteria still pass (MOE formula tests, range-search tests,
  one-command profile in under a minute).
- Unit tests check the C16001 line numbers against the Census table shell,
  the combined counts and sort order, all four threshold verdicts
  including the exact boundary, and threshold parsing.
- An end-to-end test on fixture files shows `--languages` appends the
  language rows to the CSV, and the existing test shows the CSV stays
  unchanged without it.
- A live run for all 2,500 Los Angeles County tracts returns
  LEP-by-language for the whole county in one command. Checked: Spanish
  1,458,491 of 9,307,645 people 5+.

## Maintenance

Same as before: no server and no key. One more table file per run. What
could break it: the Census Bureau changing the table-based summary-file
layout or URL (`--base-url` and `--data-dir` are the workarounds), or
reshaping C16001's language groups. C16001 has kept these 12 groups since
2016, and a unit test pins the line numbers. Thresholds are user-supplied,
so changes in federal guidance need no code change.

## Decision

**Revamp.** The lead (LEP counts for non-county service areas) is real and
sourced, and it has new evidence: the DOJ Language Map App went offline in
July 2025, and the federal LEP guidance was rescinded in March 2026 while
plans are still being written under FTA's circular and state rules. The
need sits next to `acs-area-profile`'s, combining ACS tables for a custom
area with correct MOEs, so the verdict is to extend that tool rather than
build a new one. The addition is opt-in: every existing command, flag,
text output and CSV format behaves as before. The tool reports numbers
against a threshold the user chooses. It is not legal advice, and the
README says so.
