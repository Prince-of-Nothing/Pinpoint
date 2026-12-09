# Signing and distribution

Every release artifact is built by `.github/workflows/release.yml` when a
`v*` tag is pushed on `Alpha`. The owner has no paid signing credentials yet,
so this document covers the free path first. Paid or store credentials are
listed last, as options for later.

Credentials, when they exist, go into GitHub Actions secrets on the
repository. They never go into the repository, a commit or a chat.

## Current state (free path, no credentials needed)

| Artifact | Signed | How a user installs it |
| --- | --- | --- |
| Android `.apk` | Yes, with the release key already in the repository secrets | Install the APK directly on the device |
| Android `.aab` | Yes, same key (jarsigner) | Upload to Google Play (needs a Play Console account) |
| Windows `-setup.exe` | No | Run it. Windows SmartScreen shows "Windows protected your PC": click "More info", then "Run anyway" |
| Windows `.zip` | No | Unzip and run `pinpoint-desktop.exe` |
| macOS `.dmg` / `.zip` | Ad-hoc only (no Developer ID, not notarized) | Open the DMG, drag Pinpoint to Applications, then right-click Pinpoint and choose Open the first time |
| Linux `.deb` | No (not needed) | `sudo apt install ./pinpoint-desktop-linux-amd64-<v>.deb` |
| Linux `.AppImage` | No (not needed) | `chmod +x` and run it |
| iOS `-unsigned.ipa` | No | Cannot be installed directly on an iPhone. Sideload it with AltStore or SideStore, which re-signs it on the device with a free Apple ID (apps expire after 7 days and must be refreshed). Installing from the App Store or TestFlight needs the paid Apple account below |
| Web | Not applicable | The web client is served by `pinpoint-server`; no signing |
| `SHA256SUMS.txt` | Not signed | Check each download with `sha256sum -c SHA256SUMS.txt` |

### The Android key that already exists

The repository secrets `PINPOINT_KEYSTORE_BASE64`, `PINPOINT_KEYSTORE_PASSWORD`,
`PINPOINT_KEY_ALIAS` and `PINPOINT_KEY_PASSWORD` were set on 2026-11-14, and
the dry run signed the APK and AAB with them. Keep this key forever: every
future update to an installed app must be signed with the same key. If the
owner cannot find the keystore file, a new key can be created, but that
replaces the secrets and the signing identity for every future update. Do not
replace the secrets without that decision.

## Optional paid or store paths (later)

These are not needed to build or install the artifacts above.

### Google Play

- A Google Play Console developer account (one-time registration fee).
- Enrol the app in Play App Signing and upload the AAB that CI produces.
- Store listing material: privacy policy (`/privacy` on the server),
  data-safety form (the app shares location with friends), content rating,
  screenshots and a 512 px icon (`packaging/icons/pinpoint-1024.png`, resized).

### Apple (iOS installs from the App Store or TestFlight, and macOS notarization)

- An Apple Developer Program membership (annual fee).
- `APPLE_TEAM_ID`, the bundle ID `com.pinpoint.desktop` registered as an App ID.
- iOS: an Apple Distribution certificate as `.p12` (`IOS_DIST_P12_BASE64`,
  `IOS_DIST_P12_PASSWORD`) and an App Store provisioning profile
  (`IOS_PROVISION_BASE64`).
- macOS: a Developer ID Application certificate as `.p12`
  (`MACOS_DEVID_P12_BASE64`, `MACOS_DEVID_P12_PASSWORD`) to remove the
  right-click step.
- An App Store Connect API key for notarization and TestFlight: `ASC_KEY_ID`,
  `ASC_ISSUER_ID`, `ASC_KEY_P8_BASE64`.

### Windows code signing

- Free option: SignPath Foundation offers free code signing to qualifying
  open-source projects. Check eligibility for this repository.
- Paid option: an OV code-signing certificate as `.pfx` (`WINDOWS_SIGN_PFX_BASE64`,
  `WINDOWS_SIGN_PFX_PASSWORD`), or Azure Trusted Signing. EV certificates use
  hardware tokens, so they cannot be used from CI.

### Linux

- Optional: a GPG key (`GPG_PRIVATE_KEY`, `GPG_PASSPHRASE`) to sign
  `SHA256SUMS.txt`.

## Release order

1. Land the work on `Beta` and run the gate.
2. Open the one release PR from `Beta` to `Alpha` and merge it with a merge
   commit (never a squash), as `COMMIT_RULES.md` requires.
3. Bump `version` in `Cargo.toml` in the release commit. Merging the PR publishes
   the release on its own: the workflow builds every platform, tags the merge commit
   `vX.Y.Z` and publishes it. Do not tag by hand; a manual tag races the workflow.
4. Check `SHA256SUMS.txt` on the published release against its assets. A version tag
   pushed by hand still creates a draft, which you review and publish.
