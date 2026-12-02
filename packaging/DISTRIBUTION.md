# Distribution: Obtainium and F-Droid

Status as of 2026-12-02. Nothing in this file has been submitted anywhere. Each
step that needs an outside account or a decision is listed under "Owner".

## What is ready

- **F-Droid store text** in `fastlane/metadata/android/en-US/`: title, short and
  full description, a 512 px icon, and the changelog for version code 30101
  (3.1.1). `tests/fdroid_metadata.rs` keeps these within F-Droid's limits and
  checks that the changelog matches the version in `Cargo.toml`.
- **Obtainium** installs from GitHub release assets. `release.yml` publishes
  `pinpoint-android-<version>.apk`, which Obtainium matches without any setting.
- **No tracker SDKs** were found. The Gradle project declares no third-party
  analytics or crash SDK, and `Cargo.lock` has no crate named for one. Repeat
  the check before each release.

## Owner

1. **Publish 3.1.1 as a GitHub release.** The newest release is v3.0.0, and the
   v3.1.x line has no tag yet. Obtainium users only see published releases.
   Tagging waits for your go-ahead.
2. **Keep the release signing key safe.** The release workflow refuses to
   publish without the `PINPOINT_KEYSTORE_*` secrets, which is correct. Android
   installs an update only when it is signed with the same key as the version
   already on the phone, so losing the key strands every installed copy.
3. **F-Droid submission.** It means a merge request to the `fdroiddata`
   repository from your GitHub account, with a build recipe. Not written yet;
   see the reproducibility gaps below first, because F-Droid builds from source.
4. **Exodus Privacy.** Uploading the APK to exodus-privacy.eu.org sends the
   binary to a third-party service, so it waits for your yes.

## Reproducibility gaps (found by reading the repository)

F-Droid accepts a developer-signed APK when a rebuild from source produces the
same unsigned APK. These gaps must close first:

- **No toolchain pin.** There is no `rust-toolchain.toml`. Pin the Rust version
  so F-Droid and CI use the same compiler.
- **Build paths in the binary.** Use `--remap-path-prefix` so the build folder
  is not written into the library.
- **Pin the NDK and cargo-apk versions** in the recipe.
- **Two signing passes.** `cargo-apk` signs release builds with a throwaway key
  first, and `apksigner` re-signs them with the release key later. Compare the
  unsigned APK, not the signed one.
- **Gradle zip timestamps.** Confirm that two unsigned builds are identical.

`build.rs` embeds no timestamps and the build uses `--locked`, which removes
two common sources of differences.

## How to check reproducibility

On a machine with the Android SDK and NDK, from a clean checkout of one commit,
build the unsigned release APK twice and compare the hashes. Build outputs stay
inside the checkout under `data/`.

```powershell
Get-FileHash .\data\build-a\app-release-unsigned.apk, .\data\build-b\app-release-unsigned.apk -Algorithm SHA256
```

Equal hashes mean the build is reproducible. This has not been run yet, because
this machine has no Android build in place.

## Exodus Privacy

When you say yes, upload the release APK to exodus-privacy.eu.org, copy the
report link into the release notes, and rerun it for each release.
