# 0032. Opt-in Wi-Fi Positioning on Desktops Without GPS

Date: 2026-12-14

## Status

Accepted.

## Context

Friends should only receive a position the device measured, so typed and clicked positions were
removed from sharing. Most desktop and laptop computers have no GPS, which left them unable to
share at all. The owner asked for GPS first and Wi-Fi where there is no GPS.

## Decision

We will offer Wi-Fi positioning on Linux desktops, off until the person allows it. The app lists
routers with NetworkManager (`nmcli`) and asks `api.beacondb.net`, an open database that needs no
API key. It sends router addresses and signal strength only, forbids IP-based fallback, and asks
only when the person wants their position.

Alternatives rejected: **GeoClue** needs a system package and configuration installed with
administrator rights, and can fall back to IP geolocation. **Google's and other commercial
services** need an API key and account. **IP geolocation** is ruled out by `docs/PRIVACY.md`.

## Consequences

A laptop can share a real position. Coverage depends on beaconDB's volunteers, so some places
return nothing. The service learns which routers are near the requester and the request's IP
address. A Wi-Fi fix is less exact than GPS, and its stated accuracy is published with it. Track
recording stays GPS-only. Windows and macOS are not covered.
