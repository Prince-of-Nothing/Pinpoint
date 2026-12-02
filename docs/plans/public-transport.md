# Plan: public transport

Status: plan only, 2026-12-02. Nothing is built. Owner to choose the feed and
the hosting model below.

## Goal

Show bus and tram routes and stops, and plan a trip by public transport,
offline once a city's data is installed.

## What the app has today

The on-device router (`tools/native-router`, `src/local_route.rs`) is road-only:
car, foot and bicycle profiles on an OSM road graph. It has no timetables, so
it cannot plan a transit trip. Road routing does not need to change for this.

## Data sources and licences

- **GTFS feeds from transit agencies.** The usual format for timetables. The
  licence is set by each agency, so every feed must be checked before it is
  used; some are open licences and some are not published for reuse.
- **Transitland or similar aggregators.** Collect feeds in one place. Each
  feed keeps its own licence, so the aggregator does not change the terms.
- **OpenStreetMap public transport relations.** Stops and routes, with no
  timetables. ODbL, so attribution and share-alike apply.

What was found on 2 December 2026, from public pages only (no data downloaded):

- **Chișinău: `roataway/gtfs-data` on GitHub.** GTFS static files for city
  transport, with a commit that names PUA (the bus operator). It has **no
  licence file and no reuse terms** (LICENSE returns 404), no releases or tags,
  and its last commit is from 30 March 2023, so the data may be stale. Without a
  licence it cannot be bundled. The publisher would need to grant permission,
  or the owner would need to ask PUA or the city for an open licence.
- **Ungheni: Mobility Database feed `mdb-3046`.** A GTFS feed of 19 bus routes.
  Its licence field points to the operator's open-data page, whose terms have
  not been read. The two catalogues disagree on its validity dates, so the feed
  file itself must be checked before use.
- **No national Moldovan GTFS dataset** turned up in searches.

Next step: read the Ungheni operator's terms, and ask PUA or the city about an
open licence for Chișinău. Neither should be downloaded until the owner has
approved it.

## Size

A single city's GTFS feed is usually small, in the order of a few MB, but
this must be measured on the actual feed. The budget rules in
`docs/offline/mobile-pack-budget.md` apply to any pack that includes it.

## Options for planning trips

1. **Run an OpenTripPlanner-style server.** Mature, but it adds a Java service
   to the hosting stack and a second routing engine next to the Rust one.
2. **Implement RAPTOR in Rust.** Keeps one engine and runs on the device. It is
   a sizeable piece of work and needs its own tests against known timetables.

Recommendation: start with option 2 for one city, so the offline story stays
intact. Option 1 is the fallback if the timetable work proves too large.

## Steps once the owner chooses

1. Confirm one feed and its licence. Record the attribution it needs.
2. Build the stops and routes into a region pack, and measure the size.
3. Implement trip planning against that feed, with timetable tests.
4. Show stops and routes on the map, and the planned trip in the route sheet.

## Device check

Timetable display and walking connections need a check on a phone, in a city
with real service.
