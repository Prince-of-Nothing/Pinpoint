# Plan: CarPlay and Android Auto

Status: plan only, 2026-12-02. Nothing is built. Two decisions come first, and
both are the owner's.

## Goal

Show Pinpoint's navigation on the car's screen through Apple CarPlay and
Android Auto.

## Blockers

**Android Auto.** The car interface is built with the Android Car App Library,
which is AndroidX. The project's rule is no Kotlin or AndroidX app rewrite
(`docs/adr/0017-android-java-bridge.md`, and AGENTS.md). A car interface would
therefore be a new, separate module, and that needs a decision to bend the
rule for it. Google also reviews car apps against its own app categories:
navigation is one, and the app must meet its requirements before it is listed.

**CarPlay.** CarPlay for navigation needs an entitlement that Apple approves for
each app. Without it, the app cannot appear on CarPlay at all. The car screen
is also a separate UIKit scene, so it would be a separate Swift module next to
the Rust and eframe iOS build, which does not render into a CarPlay scene.

## Decisions for the owner

1. Accept a separate Kotlin/AndroidX car module for Android Auto, as an
   exception to ADR-0017, or drop Android Auto.
2. Apply for the CarPlay navigation entitlement with Apple, or drop CarPlay.
   Approval is outside the project's control, so the timing is unknown.

## Steps once both are decided

1. Write an ADR for the car interface and its scope (navigation only, or also
   nearby places).
2. Build the car module and test it with Google's Desktop Head Unit tools.
3. For CarPlay, build the scene in Swift with the approved entitlement, and
   test with the CarPlay simulator.
4. Check on a real car head unit before release.

## Device check

Both need a car head unit or the official simulators. Nothing here can be
tested on the current build machine.
