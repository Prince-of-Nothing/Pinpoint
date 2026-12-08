# Plan: outdoor map style with contour lines

Status: plan only, 2026-12-02. Nothing is built or downloaded. Owner to choose
the data source and the size limit below.

## Goal

An outdoor map style with contour lines, usable offline from an installed
region pack. The Moldova pack is already the baseline, so contours would be
added to it or shipped as a separate optional pack.

## Data sources and licences

| Option | Licence | What it gives | Notes |
|---|---|---|---|
| SRTM 1 arc-second DEM (NASA/USGS) | Public domain (US government data) | Elevation, about 30 m | Moldova spans five 1° columns and four 1° rows, so about 20 tiles. Each raw tile is 3601×3601 16-bit, about 26 MB, used only at build time. |
| Copernicus DEM GLO-30 (ESA) | Free for use with attribution; the exact wording is in the product licence | Elevation, about 30 m, newer and cleaner in many places | Check the attribution text the licence requires before shipping. |
| OSM `ele` contour lines | ODbL (share-alike) | Contours already in OpenStreetMap, where mapped | Patchy coverage. Using them makes the derived pack ODbL, which must be attributed and shared alike. |

Recommendation: derive contours from SRTM or Copernicus at build time, so the
pack is not an ODbL derivative and the attribution stays simple. Confirm the
attribution wording with the owner before the first release.

## Size

Unknown until measured. The rule that applies is in
`docs/offline/mobile-pack-budget.md`: the Moldova pack is 132 MiB to download
and 195 MiB installed, and the document asks that a pack be re-measured before
publishing. Proposed limit for this plan: contours add no more than 50 MiB to
the installed Moldova pack. That number is a proposal for the owner to accept
or change.

## Steps once the owner chooses

1. Download the DEM tiles for the region (build machine only, under `data/`).
2. Generate contour lines at 10 m and 50 m intervals (`gdal_contour` or the
   equivalent), then write them as vector tiles into the region pack.
3. Add an outdoor style that draws them, and an offline-install check that
   the contour asset is present and hashed like the other pack files.
4. Measure the installed size and compare it with the limit above.

## Device check

Rendering needs a device or a browser. The style must be checked at phone
width in light and dark themes.
