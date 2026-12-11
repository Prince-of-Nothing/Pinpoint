# 0031. Android uses GameActivity so TalkBack can read the UI

Date: 2026-12-05

## Status

Proposed. If accepted, this supersedes the `NativeActivity` base class in
ADR-0013 and ADR-0017. Accept it only after the device gate in Consequences
passes. ADR-0013 and ADR-0017 stay as they are, because accepted ADRs are not
edited.

## Context

The 27 November accessibility review found that TalkBack reads none of the native
egui screens on Android (finding C1). The Android build uses `NativeActivity` with
eframe's `android-native-activity` feature and without its `accesskit` feature.
AccessKit's Android adapter reads GameActivity's `mSurfaceView` field, and it is
compiled only with the `accesskit_android` feature. eframe 0.32 and egui-winit 0.32
enable neither with `NativeActivity`. Only the offline-map close button and the
WebView are announced.

## Decision

We will use GameActivity as the base class of `PinpointActivity`:

- depend on `androidx.games:games-activity:4.4.0`, the version that
  android-activity 0.6 names in its README;
- enable eframe's `android-game-activity` and `accesskit` features on Android;
- depend on `accesskit_winit` 0.27 with its `accesskit_android` feature, the version
  egui-winit 0.32 uses;
- keep the Rust-side JNI bridge (ADR-0013) and the Java bridge (ADR-0017). Only the
  base class changes.

GameActivity extends `AppCompatActivity`, which rejects a window theme that is not
AppCompat-based. The window theme is therefore `Theme.Pinpoint`, which
inherits `Theme.AppCompat.NoActionBar`.

Alternatives considered:

- **Keep `NativeActivity` and ship Android with a stated gap.** Rejected for now:
  TalkBack users could not use the app, and the store listing could not claim
  accessibility.
- **Wrap the web client in a WebView.** Kept as the fallback. It reverses ADR-0007
  and needs a server for the first load, which conflicts with offline-first.
- **Native Android views over the egui surface.** Rejected: two UIs to keep in step.

## Consequences

Easier: egui and the shared Rust code stay as they are, and TalkBack can read the
native screens without a rewrite.

Harder: the base class is AppCompat, so the window theme changes and one AndroidX
dependency is added. The change has not yet been built with the Android NDK or
run on a device in this repository. The Java and Gradle changes were read, not
compiled.

Device gate before acceptance, on a phone with TalkBack:

1. The app starts and reaches sign-in with no crash at launch.
2. The phone tab bar announces the selected tab.
3. The sign-in fields are announced with their visible names.
4. The emergency alert button is announced by name.
5. Share intents, the `pinpoint://` deep link and the offline-map WebView still work
   as ADR-0017 describes.

If the gate fails, the fallback is the WebView route, which needs its own ADR.
