# OpenStreetMap Ecosystem: services, ODbL licensing, tile policy, self-hosting

## Key Question 1: What is OpenStreetMap (OSM) and who operates it (OpenStreetMap Foundation)?

### Takeaway
OpenStreetMap is a free, editable geographic database built by a global community of volunteers, founded by Steve Coast in 2004; its core servers, domain names, and trademarks are operated by the OpenStreetMap Foundation (OSMF), a UK-registered not-for-profit company limited by guarantee funded by donations and memberships.

### Cited Findings
- OpenStreetMap is a free, editable geographic database built by a global community of volunteers; its open data powers custom maps, mobile apps, navigation devices, and research worldwide. — [About OpenStreetMap, OSM Wiki](https://wiki.openstreetmap.org/wiki/About_OpenStreetMap)
- OpenStreetMap was founded by Steve Coast in 2004 in the United Kingdom; on 22 August 2006 the OpenStreetMap Foundation was established to support the project's growth and infrastructure. — [About OpenStreetMap, OSM Wiki](https://wiki.openstreetmap.org/wiki/About_OpenStreetMap)
- The OpenStreetMap Foundation (OSMF) is a UK non-profit company limited by guarantee that operates core servers, holds the domain names and trademarks, coordinates volunteer working groups, and raises funds through donations and memberships; it supports the project without controlling day-to-day mapping. — [About OpenStreetMap, OSM Wiki](https://wiki.openstreetmap.org/wiki/About_OpenStreetMap)
- openstreetmap.org and many related services are formally operated by the OpenStreetMap Foundation (OSMF) on behalf of the community; use of all OSMF-operated services is governed by the OSMF Terms of Use. — [OpenStreetMap legal page](https://openstreetmap.org/about/legal)
- The OSMF is an organization that performs fund-raising; one major expense is acquiring and maintaining the servers that host OSMF services. — [About OpenStreetMap, OSM Wiki](https://wiki.openstreetmap.org/wiki/About_OpenStreetMap)

### Inferences
- OSMF-operated services (tile servers, Nominatim, Overpass public instances, the OSM API) run on donated hardware with limited capacity, so usage policies exist to protect them for the editing community.

### Gaps
- Current OSMF annual budget, server capacity figures, or exact donation totals are not captured here (no primary source consulted for those figures).

## Key Question 2: What is the ODbL and what attribution requirements does it impose?

### Takeaway
The OpenStreetMap database is published under the Open Data Commons Open Database License (ODbL) 1.0, which permits free sharing, adaptation, and commercial use, but requires attribution of the database/works produced from it, share-alike for adapted databases used publicly, and keeping original notices intact; small extractions may be covered by fair usage/fair dealing.

### Cited Findings
- OpenStreetMap publishes its database under the Open Database License (ODbL), allowing anyone to use, modify, and share the data for personal, educational, non-profit, or commercial purposes as long as OpenStreetMap is credited as described at openstreetmap.org/copyright. — [About OpenStreetMap, OSM Wiki](https://wiki.openstreetmap.org/wiki/About_OpenStreetMap)
- The ODbL summary ("You are free") permits: to share (copy, distribute and use the database), to create (produce works from the database), to adapt (modify, transform and build upon the database). — [ODbL Summary, Open Data Commons](https://opendatacommons.org/licenses/odbl/summary)
- Attribution requirement: you must attribute any public use of the database, or works produced from the database, in the manner specified in the ODbL; for any use or redistribution of the database or works produced from it, you must make clear to others the license of the database and keep intact any notices on the original database. — [ODbL Summary, Open Data Commons](https://opendatacommons.org/licenses/odbl/summary)
- Share-alike requirement: if you publicly use any adapted version of this database, or works produced from an adapted database, you must also offer that adapted database under the ODbL. — [ODbL Summary, Open Data Commons](https://opendatacommons.org/licenses/odbl/summary)
- Keep-open requirement: if you redistribute the database or an adapted version, you may use technological measures that restrict the work (e.g. DRM) only as long as you also redistribute a version without such measures. — [ODbL Summary, Open Data Commons](https://opendatacommons.org/licenses/odbl/summary)
- ODbL does not restrict commercial use; the only obligations are attribution and share-alike for derivative databases. — [ODbL: OpenStreetMap Attribution & Commercial Use](https://osm2cdr.com/en/blog/open-data-licenses-osm)
- Nominatim data is provided under the ODbL license which requires share-alike (although small extractions are likely to be covered by fair usage / fair dealing). — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- OSMF Attribution Guidelines exist for how to display licence attribution (typically bottom-right: "© OpenStreetMap contributors"). — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)

### Inferences
- A privacy-focused app that derives map tiles or features from OSM data must display "© OpenStreetMap contributors" attribution visibly and must not strip it behind toggles or off-screen.
- If the app adapts the OSM database and publishes the adapted database publicly, it must license that adapted database under ODbL too.

### Gaps
- Exact required attribution wording and placement per medium (web, mobile, print) is in the OSMF Attribution Guidelines page, which was not fetched in full here.

## Key Question 3: What are Nominatim (geocoding), OSRM (routing), and Overpass (POI queries), and what are their usage policies / rate limits?

### Takeaway
Nominatim is the OSMF geocoding/search service (max 1 request/second absolute, no bulk geocoding, no auto-complete, attribution required); OSRM is an OSM-based routing engine whose public demo instances are for light non-commercial use (no published hard numeric limits); Overpass is a read-only API for querying OSM data/POIs (guideline ~10,000 requests/day and <1 GB/day on public instances; run your own instance for higher demand).

### Cited Findings — Nominatim
- OSM's Nominatim service mainly powers the search bar on openstreetmap.org; it runs on donated servers with very limited capacity; external users are asked to limit use and adhere to the usage policy. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Absolute maximum of 1 request per second; no heavy uses. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Provide a valid HTTP Referer or User-Agent identifying the application; stock library User-Agents will not do; clearly display attribution. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- End-user-triggered use (e.g. user searches) is OK for moderate numbers of users; the 1 req/sec limit applies per website/application (sum of all users). — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Apps must be able to switch the service at OSMF's request at any time, without requiring a software update; setting up a proxy and caching is recommended. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Bulk geocoding of larger amounts of data is not encouraged; single thread, one machine only; scripts running longer than a day or at regular intervals restricted to 4 requests per minute; results must be cached; repeated identical queries may be classified as faulty and blocked. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Strictly forbidden (bannable): auto-complete search implemented via the API, systematic queries (reverse grid queries, complete lists of postcodes/towns, downloading all POIs in an area), scraping details pages, reselling geocoding results (package/vehicle tracking and API resellers must run their own service). — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)
- Alternatives: commercial third-party providers (listed on the Nominatim wiki page) or installing your own Nominatim instance. — [Nominatim Usage Policy, OSMF](https://operations.osmfoundation.org/policies/nominatim)

### Cited Findings — OSRM
- OSRM is a routing service based on OpenStreetMap data; computes routes, trips, isochrones, and travel distance matrices. — [Interface Between R and OSRM](https://riatelab.r-universe.dev/osrm)
- The public demo (router.project-osrm.org) and the FOSSGIS instances (routing.openstreetmap.de) are for light, non-commercial use. — [Provider-pluggable geocoding and routing](https://honua.gitbook.io/honuaio/build-on-honua/javascript-sdk/reference/geocoding-routing-providers)
- OSRM usage policy forbids heavy usage; an app where every user calls the service every 3–5 seconds falls under very heavy usage. — [OSRM Route API rate limit, OSM Community](https://community.openstreetmap.org/t/osrm-route-api-rate-limit/114082)
- Rate limiting has recently been introduced on the OSRM servers because they are subject to abuse. — [Openstreetmap.org route dragging broken, OSM Community](https://community.openstreetmap.org/t/openstreetmap-org-route-dragging-broken/144211)
- OSRM API documentation: persistent connections limited to 512 requests per connection, no more than 5 seconds between requests. — [OSRM API Documentation v5.23.0](https://project-osrm.org/docs/v5.23.0/api/)

### Cited Findings — Overpass API
- Overpass API public instances serve around 30,000 daily users; each server can fulfill about 1 million requests per day; two servers listen on overpass-api.de (gall.openstreetmap.de and lambert.openstreetmap.de). — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)
- Broad guideline to stay within safety margins: maximum ~10,000 requests per day and download volume below ~1 GB per day. — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)
- For anything that runs regularly, divide by 100: about 100 queries and 1 GB... (per overpass.ch secondary guidance); about 10,000 queries and 1 GB a day for one-off use is fine. — [Overpass API rate limits: fixing 429 Too Many Requests](https://overspan.dev/blog/overpass-429-rate-limits)
- Rate limits are per (anonymized) user identified by IP address (IPv4 full address; IPv6 upper 64 bits); requests denied due to rate limit answered with HTTP 429. — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)
- Default run-time limit 180 seconds; default max memory 512 MiB; per-request [timeout:] and [maxsize:] declarations; server admits a request only if it uses at most half of remaining resources. — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)
- Problematic behavior: tens of thousands of identical requests per day from one address, querying individual OSM elements millions of times, stitching bounding boxes to scrape the full world, setting up an app for more than just OSM mappers relying on public instances as backend. — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)
- For complete datasets, use the OSM planet or a regional extract instead of Overpass; for higher demand than public limits, run your own Overpass instance. — [Overpass API Commons, dev.overpass-api.de](https://dev.overpass-api.de/overpass-doc/en/preface/commons.html)

### Inferences
- For a privacy-focused location-sharing app, the public Nominatim/Overpass instances are suitable only for light, interactive, user-triggered lookups with caching; any systematic or bulk querying requires a self-hosted instance or a commercial provider.
- OSRM public instances are not a dependable production routing backend (light non-commercial use only, rate limiting in force); production routing needs a self-hosted OSRM or commercial provider.

### Gaps
- OSRM does not publish a single hard numeric rate limit for its public demo servers in sources consulted; exact limits are undocumented here (gap).
- Whether OSMF operates an official public OSRM instance, or only third-party demo instances, is not confirmed by primary sources consulted (gap).

## Key Question 4: What are the OSMF Tile Usage Policy restrictions (no bulk downloading, no tile.openstreetmap.org for production)?

### Takeaway
The OSMF Tile Usage Policy applies to Standard (OpenStreetMap Carto) raster tiles at tile.openstreetmap.org: tiles are free but the servers are donation-funded with best-effort availability and no SLA; users must use the HTTPS URL, give visible attribution, send a valid identifying User-Agent (and Referer from web), cache tiles honoring HTTP headers (min 7 days), use HTTP/2 or HTTP/3; bulk downloading/scraping, offline/prefetch use, no-cache headers, library-default User-Agents, and referer-stripping are prohibited and can lead to blocking without notice; OSMF does not recommend caching proxies; commercial services should not rely on tile.openstreetmap.org for production since access may be withdrawn at any point.

### Cited Findings
- OSM data is free for everyone to use; the tile servers are not — they are funded by donations and sponsorship, capacity is limited, and heavy/inappropriate use harms others' ability to edit and view the map; access may be blocked without notice if usage degrades the service. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Availability is best-effort: there is no SLA or guarantee; all OSMF services are covered by the OSMF Terms of Use. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Must use correct URL: https://tile.openstreetmap.org/{z}/{x}/{y}.png (HTTPS only; HTTP prohibited). — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Must provide visible licence attribution following the OSMF Attribution Guidelines, typically "© OpenStreetMap contributors", not hidden beneath UI/toggles/off-screen. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Must send a valid HTTP User-Agent clearly identifying the application (library defaults such as okhttp, Go-http-client, python-requests, Java, curl will be blocked); from web pages a valid HTTP Referer must be sent; no restrictive Referrer-Policy. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Must cache tiles locally according to HTTP caching headers, or at least 7 days if the cache cannot read them; must not send Cache-Control: no-cache / Pragma: no-cache by default; conditional requests (If-None-Match / If-Modified-Since) recommended. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Support HTTP/2 or HTTP/3 recommended; avoid hard-coding the tile URL so it can be switched without a software update. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Bulk downloading ("scraping") is any pre-emptive fetching of tiles other than those a user is actively viewing, including pre-seeding areas, building tile archives (.zip/.mbtiles) for later distribution, automated scans across wide bounding boxes (especially z≥14), and headless bots forcing rendering. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Offline use is not permitted on tile.openstreetmap.org; "download city/country for offline use" or "save area for later" rely on prefetch/bulk downloading and are prohibited. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- OSMF generally does not recommend putting a caching proxy in front of tile.openstreetmap.org; if done, it must set a clear contactable User-Agent and honor caching headers / 7-day TTL. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Do not submit personal or confidential data to OSMF services; anonymized aggregated usage data (tiles accessed, websites/apps using the service) is published at planet.openstreetmap.org/tile_logs/. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Commercial services, or those that seek donations, should be aware access may be withdrawn at any point; you may no longer be able to serve paying customers if access is withdrawn. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- If you cannot meet these requirements, use an alternative OSM-derived service (raster tile providers list, commercial providers, Shortbread tiles) or run your own tiles (switch2osm.org). — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)

### Cited Findings — Vector tiles (vector.openstreetmap.org)
- OpenStreetMap's vector tiles at vector.openstreetmap.org are a separate service with its own usage policy; correct URL https://vector.openstreetmap.org/$VERSION/{zoom}/{x}/{y}.mvt plus tilejson.json. — [Vector Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/vector/)
- Requirements: clearly display license attribution (normally bottom-right); do not encourage copyright infringement; recommended not to hardcode the URL; recommended link to https://www.openstreetmap.org/fixthemap; recommended contact email. — [Vector Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/vector/)
- Technical: valid User-Agent identifying application (faking another app's UA will get you blocked); valid Referer from web pages; no no-cache headers; cache tile downloads per HTTP Expiry Header or minimum 7 days; HTTP/2 or HTTP/3 recommended. — [Vector Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/vector/)
- Bulk downloading (creating a tile archive or downloading for offline usage) is prohibited; other providers such as Shortbread have bulk tiles available as packages. — [Vector Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/vector/)
- Shortbread tiles are mentioned elsewhere as an OSM-derived vector tile provider with bulk download packages. — [Shortbread tiles download](https://shortbread-tiles.org/download/) (referenced from Vector Tile Usage Policy)

### Inferences
- tile.openstreetmap.org is unsuitable as a production tile backend for a privacy-focused app (no SLA, blocking without notice, no offline/prefetch allowed); the app should use a third-party OSM-derived provider, vector tiles with offline-capable terms, or self-hosted tiles.
- Offline map support (a likely requirement for location-sharing/privacy apps) is explicitly forbidden on OSMF tile servers and must be served from self-hosted or permissively-licensed tile packages.

### Gaps
- Exact enforced rate limits (requests per second/IP) for tile.openstreetmap.org are not published as hard numbers in the policy (only "absolute maximum" concepts for Nominatim); enforcement is behavioral (blocking without notice).

## Key Question 5: What are the options for self-hosting OSM tiles (vector tiles, PMTiles, raster tiles) and what are the cost/complexity trade-offs?

### Takeaway
Self-hosting ranges from simplest (a single static PMTiles file on object storage, read by the browser via HTTP range requests, no tile server/database/API keys) to most complex (a full raster tile stack: PostGIS + osm2pgsql + renderd/mod_tile or TileServer GL); vector tiles/PMTiles shift rendering to the client and reduce server load, while raster tile serving requires ongoing server operation and re-rendering for data updates.

### Cited Findings
- Vector tiles are an alternative to raster tiles, typically rendered client-side using a style; they can be hosted by third parties or self-hosted, and where provider terms permit can be packaged for offline use. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Vector tile overview: https://wiki.openstreetmap.org/wiki/Vector_tiles. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)
- Up-to-date self-hosting guidance: switch2osm.org (Serving your own tiles; manually building a tile server Ubuntu 20.04 LTS describes the OSM tile server stack). — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/) and [switch2osm Serving your own tiles](https://switch2osm.org/serving-tiles/)
- Tiles from a third-party provider are the simplest way to use OSM and offer clarity of cost; serving your own tiles is the self-hosted alternative. — [switch2osm Serving your own tiles](https://switch2osm.org/serving-tiles/)
- PMTiles: a single static file containing vector tile data designed to be hosted on static hosting; MapLibre's PMTiles plugin reads each tile straight out of the file with HTTP range requests; any static host or object storage supporting range requests works; no tile server, no database, no API keys. — [Self-hosting map tiles: PMTiles or TileServer GL](https://mapricot.com/guides/self-host-map-tiles) and [Serving a custom vector web map using PMTiles and maplibre-gl](https://til.simonwillison.net/gis/pmtiles)
- Protomaps go-pmtiles Docker image serves PMTiles via the PMTiles HTTP API; a webserver serves styles/sprites/fonts and proxies tile requests. — [Map Sovereignty - Self-Hosted Vector Tiles with Protomaps and PMTiles](https://leoneljdias.github.io/posts/map-sovereignty)
- A whole basemap can become one static file on object storage read directly by the browser with HTTP range requests (Protomaps .pmtiles derived from OSM). — [Self-Host OpenStreetMap Vector Tiles with PMTiles](https://hititmedya.com/blog/self-host-openstreetmap-tiles-pmtiles)
- TileServer-GL pipeline: tile data (Protomaps .pmtiles world file derived from OSM) + tile server. — [Your Maps, Your Server: Self-Hosting OpenStreetMap](https://medium.com/@dunkelheit/your-maps-your-server-self-hosting-openstreetmap-so-you-never-depend-on-google-again-9796b68c0c3c)
- kvtiles: self-hosted maps with PMTiles/MBTiles key-value storage and server. — [GitHub akhenakh/kvtiles](https://github.com/akhenakh/kvtiles)

### Inferences
- For a privacy-focused app wanting offline maps with minimal ops, PMTiles on static/object storage is the lowest-complexity self-host option: no running service to secure or patch, works offline once downloaded, data under ODbL with attribution.
- Full raster self-hosting (switch2osm stack) gives complete control but incurs server operation cost, storage for planet-scale extracts, and re-rendering complexity; justified only when third-party/PMTiles options are insufficient.

### Gaps
- Concrete cost figures (USD/month) for self-hosted tile servers at various scales are not captured (no primary source with pricing consulted).
- Build time and storage size for a full-world vs. regional extract tile server are not captured (gap).

## Key Question 6: What are alternative open map data sources (OpenFreeMap, EOX Sentinel-2, Terrain Tiles on AWS)?

### Takeaway
Alternatives to OSMF-operated services include OpenFreeMap (free, no-key, no-limit public OSM vector tiles, also self-hostable, donation-funded), EOX Sentinel-2 cloudless satellite imagery (CC BY 4.0, modified Copernicus Sentinel data, AWS requester-pays S3 / WMS), and AWS Terrain Tiles (open elevation dataset); commercial OSM providers are listed on switch2osm.org and the OSM wiki.

### Cited Findings
- OpenFreeMap serves OpenStreetMap vector tiles and ready styles for MapLibre; no account, no key, no cookie, no cap on map views on the public instance; aims to cover running costs through donations. — [OpenFreeMap](https://openfreemap.org)
- OpenFreeMap: no limits on number of map views or requests; no registration, no user database, no API keys, no cookies; fully open-source; can be self-hosted or use the public instance. — [OpenFreeMap: Free Open-Source Map Tiles for Websites and Apps](https://openfreemap.org) and [Show HN: OpenFreeMap](https://news.ycombinator.com/item?id=41593463)
- OpenFreeMap offline downloads are allowed up to 3,000 tiles and 50 MB per download. — [OpenFreeMap Quick Start Guide](https://openfreemap.org/quick_start)
- OpenFreeMap publishes its full production setup; design uses no tile server process at all. — [free vector tiles, self-hosted or public](https://hysenlabs.com/projects/hyperknot-openfreemap)
- Elevation from AWS Terrain Tiles open dataset; Sentinel-2 cloudless by EOX IT Services GmbH (CC BY 4.0), containing modified Copernicus Sentinel data. — [Credits & licences, project-apex.site](https://project-apex.site/legal)
- Sentinel-2 cloudless original tiles available on an AWS S3 bucket using "requester pays" (accessor pays data transfer). — [EOX, Sentinel-2 cloudless original tiles available](https://eox.at/2017/03/sentinel-2-cloudless-original-tiles-available)
- EOX::Maps offers an (almost) cloudless Sentinel-2 map of the world as open data, usable via WMS (tiles.maps.eox.at) or downloaded as rendered image mosaics. — [EOX::Maps](https://maps.eox.at/) and [The global and cloudless Sentinel-2 map by EOX](https://s2maps.eu)
- Sentinel-2 mission data is in the Registry of Open Data on AWS (earth-search.aws.element84.com STAC API, Cloud-Optimized GeoTIFFs). — [Sentinel-2 - Registry of Open Data on AWS](https://registry.opendata.aws/sentinel-2/)
- OSMF Tile Usage Policy lists alternatives: community raster tile providers (wiki), commercial OSM software/services (wiki, switch2osm.org/providers), Shortbread tiles, and self-hosting via switch2osm.org. — [Tile Usage Policy, OSMF](https://operations.osmfoundation.org/policies/tiles/)

### Inferences
- OpenFreeMap is the closest drop-in replacement for tile.openstreetmap.org for vector tiles with no key and permissive offline terms, but it is donation-funded with no SLA — production use should consider self-hosting OpenFreeMap or a commercial provider.
- EOX Sentinel-2 provides global cloudless satellite basemaps under CC BY 4.0 (attribution required), suitable as an imagery layer complementary to OSM vector tiles; AWS requester-pays means the app operator pays egress/access costs.

### Gaps
- OpenFreeMap's data update cadence, world coverage, and long-term sustainability guarantees are not captured (no primary source consulted for those specifics).
- Pricing terms for commercial OSM providers (switch2osm.org/providers) are not captured here (gap).
