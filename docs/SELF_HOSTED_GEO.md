# Self-hosted map, search and routing

The web map, the Android and desktop maps use three services. Each has a
self-hosted option, and the public defaults are demo-only (see
[`OSM_POLICY.md`](OSM_POLICY.md)).

| Need | Self-hosted | Set in |
|------|-------------|--------|
| Basemap (Moldova) | The pack file in a folder on the server, served from disk | `PINPOINT_PACK_DIR` |
| Place search and reverse | Nominatim, built from the Moldova extract | `PINPOINT_NOMINATIM_URL` |
| Car, foot and bike routing | OSRM (car, foot, bicycle profiles) | `PINPOINT_OSRM_URL`, `PINPOINT_OSRM_FOOT_URL`, `PINPOINT_OSRM_BIKE_URL` |
| Online basemap (optional) | OpenFreeMap, free, no key | the Online map switch |

Friend locations and account data are never sent to any of these services.

## 1. Basemap pack on the server

The pack is the published `moldova.pmtiles` and `moldova-search.sqlite`. Each
file is checked against `web/app/packs/moldova.json` (byte length and SHA-256).

```powershell
pwsh scripts/fetch-moldova-pack.ps1 -Dir C:\pinpoint\packs
$env:PINPOINT_PACK_DIR = "C:\pinpoint\packs"
```

With `PINPOINT_PACK_DIR` set, the server answers
`GET /map/packs/moldova/moldova.pmtiles` from disk, with HTTP Range, and
marks the response `X-Pinpoint-Pack-Source: local`. The web map uses that copy as
its default basemap only when the header says `local`. Without a local copy the
server proxies the release host, and every tile request then reveals the viewed
area to GitHub, so the map falls back to the online basemap or the offline
install instead.

Check it:

```powershell
curl.exe -I http://127.0.0.1:8000/map/packs/moldova/moldova.pmtiles
```

The reply should include `x-pinpoint-pack-source: local`.

## 2. Search and routing with Docker

The overlay `docker-compose.geo.yml` adds Nominatim and three OSRM services. It
downloads the Moldova extract once, processes it for each profile, and points
the map service at them.

Add to `.env` (replace the password):

```text
NOMINATIM_DB_PASSWORD=change-me-long-random
# Optional, defaults to the Geofabrik Moldova extract:
# GEO_PBF_URL=https://download.geofabrik.de/europe/moldova-latest.osm.pbf
```

Start the stack with the overlay:

```powershell
docker compose -f docker-compose.yml -f docker-compose.geo.yml up -d
docker compose -f docker-compose.yml -f docker-compose.geo.yml ps
```

Expect the first start to take a while. The extract download is quick. OSRM
processing takes a few minutes per profile. The Nominatim import takes roughly
15 to 40 minutes, and its healthcheck allows 30 minutes before it marks the
service unhealthy. Plan for about 6 GB of RAM and 10 GB of disk.

Nothing from the geo services is published on a host port. Only the map service
reaches them, on the `pinpoint-net` network.

Before a production deployment, pin the image tags in the overlay
(`mediagis/nominatim`, `osrm/osrm-backend`, `curlimages/curl`) to versions you
have tested. This overlay was written but not run end to end on the dev machine,
because the Docker daemon there did not respond.

## 3. The basemap in the Docker stack

`docker-compose.packs.yml` fetches the pack once into a volume, checks it against
the manifest, and mounts it read-only into the map service:

```powershell
docker compose -f docker-compose.yml -f docker-compose.packs.yml up -d
```

The map service serves the file at `/map/packs/moldova/moldova.pmtiles`, with HTTP
Range. The gateway already forwards `/map/` to the map service, so no gateway change
is needed. The browser reads the basemap through the same origin as the app.

Use the three overlays together for the whole stack:

```powershell
docker compose -f docker-compose.yml -f docker-compose.packs.yml -f docker-compose.geo.yml up -d
```

Pin the image tags before production, as in section 2. The pack overlay pulls the
release from GitHub once. If you prefer a copy you already hold, put it in the
volume yourself and skip `pack-fetch`.

## Checks

- `node web/app/test/guidance.mjs` and `node web/app/test/navigation-ui.mjs` run
  in CI.
- `cargo test --locked --lib local_pack` covers the local-file serving and the
  Range rules.
- The live browser check (`node web/app/test/live-maps.cjs`, run in the web-live
  job) checks the map against the server it starts.
