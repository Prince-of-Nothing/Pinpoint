# Rust cross-platform development: eframe/egui, cargo-apk, cargo-xcodebuild, WebView

## Key Question 1: What is eframe/egui and how does it provide immediate-mode GUI for desktop Rust applications?

### Takeaway
egui is a pure-Rust immediate-mode GUI library that describes UI every frame from a struct of state, with no retained widget tree; eframe is the official framework crate that wraps egui with windowing (winit), rendering (wgpu or glow), clipboard, persistence and WASM support, letting one codebase run natively on Linux, macOS, Windows and Android or as a web app via wasm32-unknown-unknown.

### Cited Findings
- egui is an immediate-mode GUI library written in pure Rust; instead of constructing a tree of retained widget objects, you call functions every frame that describe what the UI should look like right now, and egui tessellates that into triangles to draw — egui itself knows nothing about windows, input or rendering surfaces. — [Source](https://danpokhrel.github.io/tutorial/ch01-what-is-eframe.html)
- In immediate mode there is no on-click handler and no reference to store; interaction is read immediately each frame, e.g. `if ui.button("Save file").clicked() { save(file); }`, and state simply lives on the `App` struct across frames. — [Source](https://crates.io/crates/egui); [Source](https://danpokhrel.github.io/tutorial/ch03-first-window.html)
- eframe is the "batteries-included" framework crate that wraps egui: window + event loop via winit (desktop) or browser canvas (web), renderer backed by wgpu (default) or glow (OpenGL), clipboard, state persistence to disk (RON via serde), and web/WASM support — most apps only need to depend on eframe, which re-exports egui, emath, epaint and the rendering crates. — [Source](https://danpokhrel.github.io/tutorial/ch01-what-is-eframe.html); [Source](https://github.com/emilk/egui/blob/main/crates/eframe/README.md)
- You implement `eframe::App` (especially `App::ui(&mut self, ui: &mut Ui, frame: &mut Frame)`, called each repaint) and call `eframe::run_native` from `main.rs` (native) or `eframe::WebRunner` from `lib.rs` (web). — [Source](https://docs.rs/eframe/latest/eframe/trait.App.html); [Source](https://docs.rs/eframe/latest/eframe)
- eframe compiles natively for Linux, Mac, Windows and Android, and as a web app using Wasm; it defaults to wgpu rendering with an option to switch to glow, and on Linux requires libxcb/libxkbcommon/system libraries. — [Source](https://github.com/emilk/egui/blob/main/crates/eframe/README.md); [Source](https://crates.io/crates/eframe)
- Official integrations include eframe (web/wasm + desktop/native via egui-winit + egui-wgpu or egui-glow); alternatives for embedding egui elsewhere include egui-miniquad, bevy_egui, egui_sdl2_gl, egui_glow. — [Source](https://github.com/emilk/egui/blob/main/crates/eframe/README.md); [Source](https://crates.io/crates/egui)

### Inferences
- Immediate mode removes the need to sync a retained widget tree with application state, which suits data-driven tools and maps/location apps where UI reflects fast-changing model state, but at the cost of redrawing every frame (acceptable for desktop, less so for battery-sensitive mobile).
- eframe's single `App` trait + `run_native`/`WebRunner` entry points make desktop/web code sharing straightforward, but mobile (Android/iOS) requires the separate cargo-apk / cargo-xcodebuild packaging toolchains, not a single `cargo run`.

### Gaps
- No measured eframe-specific desktop binary size or startup-time figures found in sources reviewed; figures cited are egui-agnostic.
- Whether eframe 0.37 (docs.rs version) vs 0.35 (tutorial pinned version) changes any behavioral fact for desktop packaging is unclear.

## Key Question 2: What is cargo-apk and how does it package Rust for Android (cargo-apk + Gradle/Java bridge)?

### Takeaway
cargo-apk is a cargo subcommand that cross-compiles a Rust cdylib crate for Android ABIs, wraps it in a generated NativeActivity / AndroidManifest.xml, then packages the APK using Android SDK/NDK tools (aapt, zipalign, apksigner); it is deprecated in favor of xbuild, and real GUI integration typically needs the rust-android-gradle Gradle plugin or manual JNI/Java bridge to load the Rust .so from Kotlin/Java.

### Cited Findings
- cargo-apk (rust-mobile/cargo-apk, Apache-2.0, v0.10.0) creates Android APKs from native Rust crates requiring minimal setup, ideal for apps providing a NativeActivity via the ndk crate; install via `cargo install cargo-apk`. — [Source](https://github.com/rust-mobile/cargo-apk); [Source](https://crates.io/crates/cargo-apk)
- cargo-apk requires the Cargo target to be a shared library (`crate-type = ["cdylib"]`) producing a `.so` loadable by Android's NativeActivity runtime; configuration goes under `[package.metadata.android]` with `package`, `build_targets` (armv7-linux-androideabi, aarch64-linux-android, i686-linux-android, x86_64-linux-android), `resources`, `assets`, `apk_name`. — [Source](https://github.com/rust-mobile/cargo-apk/blob/main/cargo-apk/README.md)
- `cargo apk build` produces a signed APK by: compiling Rust for Android targets, creating the package with aapt and embedding the manifest, adding native libs, aligning with zipalign, signing with apksigner — output goes to `target/<profile>/apk/<package_name>.apk`. — [Source](https://deepwiki.com/rust-mobile/cargo-apk/5.2-building-apks)
- The crates.io page for cargo-apk carries a warning: "This tool is deprecated in favour of xbuild." — [Source](https://crates.io/crates/cargo-apk)
- cargo-apk wraps user code in glue and generates a NativeActivity for Android to run; the generated `AndroidManifest.xml` can be inspected to see the NativeActivity properties. — [Source](https://blog.logrocket.com/integrating-rust-module-android-app); [Source](https://blog.svgames.pl/article/running-rust-on-android)
- To use Rust from a normal Gradle Android app, the mozilla/rust-android-gradle Gradle plugin cross-compiles a Cargo module and puts produced libraries into jniLibs, then Java loads them via `System.loadLibrary("backend")`. — [Source](https://github.com/mozilla/rust-android-gradle)
- Cross-compiling Rust for Android requires the NDK linker (e.g. `aarch64-linux-android29-clang`) set via `CARGO_TARGET_*_LINKER` env vars or `.cargo/config.toml`; cargo-apk detects the NDK and provides the linker to cargo and cc-rs. — [Source](https://rust-lang.github.io/rustup/cross-compilation.html); [Source](https://blog.traverseresearch.nl/building-pure-rust-apps-for-android-d1e388b431b8)

### Inferences
- cargo-apk alone yields a fullscreen NativeActivity Rust app, not a Rust GUI widget embeddable inside a Kotlin/Java activity; for the Pinpoint multiplatform architecture (eframe desktop + native mobile UI), the Rust core would more likely be a shared cdylib loaded via JNI from Kotlin, with UI per platform — matching ADR-0017's "Java bridge for platform APIs with no Rust binding" model.
- Because cargo-apk is deprecated in favor of xbuild, any Android build docs should reference xbuild or the Gradle plugin rather than treat cargo-apk as current best practice.

### Gaps
- No current (non-deprecated) end-to-end tool documented for packaging an egui-based Rust UI into an Android APK; gap remains between eframe's claimed Android support and practical GUI packaging.
- No APK size or build-time figures for cargo-apk/xbuild in sources reviewed.

## Key Question 3: What is cargo-xcodebuild and how does it package Rust for iOS?

### Takeaway
There are two distinct tools: cargo-xcode (generates Xcode project files from Cargo.toml so Rust staticlibs can be used as Xcode subprojects) and cargo-xcode-build-rs (a Rust wrapper around the bevy iOS Xcode build script, invoked from an Xcode build phase); neither produces an app bundle alone — iOS apps require an Xcode/Swift host app linking a Rust static library via cbindgen-written C headers, with XCFramework/lipo used to combine device + simulator architectures.

### Cited Findings
- cargo-xcode (kornelski/cargo-xcode, v1.11.x) generates Xcode project files from Cargo.toml, letting Rust libraries be used in Mac and iOS apps without leaving Xcode; supports universal binaries (lipo) and cross-compilation for iOS/tvOS/macOS/watchOS/Simulator/Mac Catalyst, Apple Silicon/Intel; recommends static libraries (.a) over cdylib to avoid duplicate std and dead-code bloat. — [Source](https://docs.rs/crate/cargo-xcode/latest/source/README.md); [Source](https://lib.rs/crates/cargo-xcode)
- cargo-xcode produces Rust-aware .xcodeproj files meant as subprojects of a regular Xcode app; no automatic bridging headers — C headers for Rust functions must be written by hand or via cbindgen. — [Source](https://docs.rs/crate/cargo-xcode/latest/source/README.md)
- cargo-xcode-build-rs (ActuallyHappening/cargo_xcode_build_rs, v0.2.3) is a 100% Rust wrapper around the bevy mobile example's build_rust_deps.sh script; invoked as `cargo xcode-build-rs --manifest-dir . xcode` inside an Xcode build script, with a `test` subcommand for iOS simulator builds; config via `[package.metadata.xcode-build-rs.ios]` (default-features, features, extra_flags). — [Source](https://docs.rs/cargo-xcode-build-rs/latest/cargo_xcode_build_rs); [Source](https://lib.rs/crates/cargo-xcode-build-rs)
- Official Rust iOS targets: `aarch64-apple-ios` (device, ARM64), `aarch64-apple-ios-sim` (simulator ARM64), `x86_64-apple-ios` (Intel simulator), tier 2; require the iOS SDK from Xcode, min deployment iOS 10.0, cross-compiled from macOS; rustc respects `IPHONEOS_DEPLOYMENT_TARGET`. — [Source](https://doc.rust-lang.org/stable/rustc/platform-support/apple-ios.html); [Source](https://doc.rust-lang.org/stable/rustc/platform-support.html)
- Real-world iOS Rust packaging (matrix-rust-sdk) compiles a cdylib/staticlib via cargo for iOS + simulator, runs uniffi-bindgen to generate C header/modulemap/Swift bindings, then `xcodebuild -create-xcframework` to produce a fat .xcframework consumable by Xcode; debug builds iterate in Rust, release builds for TestFlight. — [Source](https://github.com/matrix-org/matrix-rust-sdk/blob/main/bindings/apple/README.md); [Source](https://mobilesystemdesign.substack.com/p/multiplatform-with-rust-on-ios-2c4)
- cargo-xcode explicitly does not make app bundles: "If you want to build a Mac GUI app, create one as ObjC or Swift project in Xcode and call Rust code via a Rust static library, or use Tauri." — [Source](https://docs.rs/crate/cargo-xcode/latest/source/README.md)
- There is no widely documented "cargo-xcodebuild" single command that builds and runs iOS apps from pure Rust; the Reddit announcement describes automating routines to run Rust apps on iOS with small Cargo.toml changes, but details are sparse. — [Source](https://www.reddit.com/r/rust/comments/s0222w/introducing_cargoxcodebuild_helps_cargo_build_and)

### Inferences
- iOS Rust integration is inherently hybrid: Rust code is a native library consumed by an Xcode/Swift UI host; pure-Rust iOS GUI apps are not practical with current tooling (eframe's Android claim notwithstanding, iOS GUI via egui has no documented cargo-level path).
- Code sharing on iOS works best at the logic layer (FFI/uniffi C API → Swift), mirroring the Android JNI approach, not at the UI layer.

### Gaps
- No authoritative "cargo-xcodebuild" README or docs page found (only cargo-xcode-build-rs and cargo-xcode); whether "cargo-xcodebuild" is a distinct current tool is unresolved.
- No iOS binary size or build-time figures in sources reviewed.

## Key Question 4: What are WebView options for Rust desktop (webview2 on Windows, WebKitGTK on Linux, WKWebView on macOS, wry/tao)?

### Takeaway
wry (tauri-apps/wry, v0.58.2) is the standard cross-platform Rust WebView abstraction: WebView2 (Edge/Chromium) on Windows, WKWebView (WebKit) on macOS/iOS, WebKitGTK on Linux, Android System WebView via JNI; it pairs with windowing crates tao or winit, requires only the system WebView (small bundle), and is the engine behind Tauri — contrasted with Tauri 3's optional CEF runtime which ships its own Chromium (large bundle, identical rendering).

### Cited Findings
- wry is a cross-platform WebView rendering library; requires a running event loop and a window implementing `HasWindowHandle` (or gtk container on Linux X11/Wayland); pairs with tao or winit. — [Source](https://docs.rs/wry); [Source](https://crates.io/crates/wry)
- Platform engines: Windows = Microsoft Edge WebView2 (Chromium, supports Win 7–11); macOS = native WebKit/WKWebView (link `-l framework=WebKit` when cross-compiling via osxcross); Linux = WebKitGTK (requires GTK, init gtk + run its loop alongside winit on X11; `build_gtk` for Wayland); Android = Android System WebView via JNI/Kotlin bridge. — [Source](https://docs.rs/wry/latest/wry/#platform-considerations); [Source](https://github.com/tauri-apps/wry/blob/dev/src/lib.rs)
- DeepWiki platform-implementation mapping confirms: Windows WebView2 via webview2-com COM interfaces; macOS/iOS WKWebView via objc2-web-kit; Linux WebKitGTK via webkit2gtk; Android WebView via JNI. — [Source](https://deepwiki.com/tauri-apps/wry/3-platform-implementations)
- wry v0.58.2 Cargo.toml shows runtime OS selection: Linux needs webkit2gtk v3 + gtk 0.19 + javascriptcore-rs v2; Windows needs webview2-com 0.39 + windows-core 0.62; Apple targets need objc2. — [Source](https://github.com/tauri-apps/wry/blob/dev/Cargo.toml)
- Tauri's README confirms Tauri uses tao for windowing on macOS/Windows/Linux/Android/iOS and wry for rendering with WKWebView (macOS/iOS), WebView2 (Windows), WebKitGTK (Linux), Android System WebView (Android). — [Source](https://github.com/tauri-apps/tauri)
- Tauri 3.0 offers two webview runtimes: wry (system WebView, small bundle, platform-varying rendering) and tauri-runtime-cef (bundled Chromium, large bundle, identical rendering); wry remains the Tauri 2 default. — [Source](https://v3.tauri.app/develop/webview-runtime)
- Alternative native WebView crate exists (`webview2` for Windows specifically), but wry is the dominant cross-platform choice; no equivalent single-crate abstraction matches wry's four-platform coverage in the sources reviewed. — [Source](https://docs.rs/wry)

### Inferences
- For a Rust desktop app that needs embedded HTML/CSS/JS UI, wry + tao/winit gives native WebViews with a small binary; for a pure native Rust GUI, eframe/egui is the alternative — the two are not complementary in one window without extra embedding work.
- WebView rendering consistency differs by platform (WebView2 vs WKWebView vs WebKitGTK versions), which matters for location-sharing map UIs if maps are rendered in HTML.

### Gaps
- No direct comparison of wry vs raw webview2-com / webkit2gtk-sys binary size or startup found.
- No documentation found for embedding a wry WebView inside an eframe/egui window (mixed UI toolkit).

## Key Question 5: What is Rust's memory safety model and how does it benefit location-sensitive applications?

### Takeaway
Rust enforces memory safety at compile time via ownership (one owner, move semantics, drop on scope exit), borrowing (&T shared / &mut T exclusive, enforced by the borrow checker), and lifetimes — no garbage collector, no data races in safe code; this eliminates classes of bugs (use-after-free, double-free, dangling pointers) that are especially risky in location-sensitive apps handling precise user coordinates and auth tokens.

### Cited Findings
- Ownership rules: each value has one owner, one owner at a time, value dropped when owner goes out of scope; Rust never auto deep-copies; moves invalidate the source. — [Source](https://doc.rust-lang.org/stable/book/ch04-01-what-is-ownership.html)
- The borrow checker enforces: variables initialized before use, no double moves, no move while borrowed, no access while mutably borrowed, no mutation while immutably borrowed; operates on MIR with non-lexical lifetimes. — [Source](https://rustc-dev-guide.rust-lang.org/borrow_check.html); [Source](https://doc.rust-lang.org/stable/book/ch10-03-lifetime-syntax.html)
- References are guaranteed to never dangle: the compiler rejects returning `&s` to a local, and prevents use-after-free patterns like pushing to a Vec while holding `&data[0]`. — [Source](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html); [Source](https://doc.rust-lang.org/nomicon/ownership.html)
- Aliasing/mutability rule: for an object T you may have either several immutable references or one mutable reference, never both — enforced at compile time (Cell/RefCell for interior mutability, Mutex/RwLock for cross-thread). — [Source](https://doc.rust-lang.org/std/cell)
- Ownership makes Rust "completely memory-safe and efficient, while avoiding garbage collection" — no GC pauses, deterministic drop. — [Source](https://doc.rust-lang.org/nomicon/ownership.html)
- `unsafe` Rust exists for FFI/raw pointers etc.; memory-safety bugs in safe Rust must be inside `unsafe` blocks, so unsafe surface is auditable and keepable small. — [Source](https://doc.rust-lang.org/stable/book/ch19-01-unsafe-rust.html)

### Inferences
- For a location-sharing app (Pinpoint), Rust's model means GPS coordinates, session cookies, CSRF tokens and friend graphs are handled without GC nondeterminism and without entire bug classes (use-after-free of location buffers, dangling references to user data) — beneficial for privacy/security, though FFI boundaries to platform location APIs (Android LocationManager, CoreLocation) remain `unsafe` and must be audited.
- Deterministic drop is also useful for zeroing sensitive buffers (secrets/tokens) on scope exit.

### Gaps
- No quantified data on Rust vs GC-language memory usage for location workloads in sources reviewed.
- No evidence cited on whether Rust's safety model actually reduces location-data leaks in production apps (inference only).

## Key Question 6: How does Rust cross-platform compare to Flutter, React Native, Electron, and native Kotlin/Swift in terms of binary size, startup time, and code sharing?

### Takeaway
Rust (Tauri/wry or eframe) produces small, fast-starting native binaries because it uses system WebViews and ships no language runtime; Flutter bundles its own engine (Impeller/Skia), React Native ships a JS runtime + bridge, Electron bundles Chromium+Node.js (largest, ~80–180 MB, ~460 ms cold start), while native Kotlin/Swift is smallest/fastest but requires per-platform UI rewrite; code sharing is highest for pure-Rust logic via FFI/JNI uniffi on mobile and a single eframe codebase for desktop+web, lowest when UI must be native on each mobile platform.

### Cited Findings
- Desktop benchmark (one app, six stacks, Windows Ryzen 7 7840HS): cold start — React Native Windows 502 ms, Electron 546 ms, Tauri 614 ms, Flutter 2.3 s (mostly engine init before main), MAUI Blazor 5 s first then ~1.4 s; idle working set — React Native 143 MB, Electron/Tauri/WebView2 variants count all child processes; Tauri smallest download with a web team. — [Source](https://github.com/adarSonmez/desktop-framework-benchmark); [Source](https://medium.com/@adarsonmez/i-built-the-same-desktop-app-six-times-heres-what-each-framework-really-costs-970aa493441b)
- Tauri vs Electron vs Flutter (3 OS, 14 weeks): Hello World bundle macOS — Tauri 12 MB, Flutter 45 MB, Electron 180 MB; idle RAM 1 hr — Tauri 52 MB, Flutter 110 MB, Electron 450 MB; cold startup macOS M3 Max — Tauri 120 ms, Flutter 280 ms, Electron 460 ms. — [Source](https://www.johal.in/we-tested-2026-desktop-app-frameworks-tauri-20-tested)
- 2026 framework comparison table: binary size (Android) — Flutter 8–12 MB, React Native 12–18 MB, KMP ~5 MB, Tauri 600 KB–10 MB, Electron 80–150 MB; startup — Flutter 400–800 ms, RN 600–1200 ms, KMP 300–600 ms, Tauri <0.5 s, Electron 1–2 s; idle memory — Tauri 30–40 MB, RN 120 MB, Flutter 145 MB, Electron 200–300 MB. — [Source](https://codenote.net/en/posts/cross-platform-dev-tools-comparison-2026)
- Mobile benchmark (Pixel 7a / iPhone 13, release): cold start — Flutter 620/480 ms (fastest), KMP native 690/520 ms, RN 740/560 ms, KMP Compose MP 810/610 ms; APK/IPA arm64 — RN 12.8/19.1 MB (smallest), KMP 13.5/18.4 MB, Flutter 19.2/28.5 MB; idle PSS — KMP native 168 MB leanest, RN 185 MB, Flutter 210 MB. — [Source](https://jonesconsortium.com/cross-platform-framework-benchmark)
- 2023 ACM empirical study (tic-tac-toe): app sizes — Kotlin 11.06 MB, Flutter 93.32 MB, React Native 98.06 MB; memory — Kotlin baseline, Flutter +1.6%, RN +13.3%. — [Source](https://dl.acm.org/doi/10.1145/3590837.3590897)
- Architecture classes: Flutter = custom renderer (Impeller/Skia), consistent UI, engine bundled; React Native = native UI + JS bridge (JSI/Fabric New Architecture); KMP = shared logic, native UI per OS or Compose MP; Tauri/Electron = WebView-based, system WebView vs bundled Chromium. — [Source](https://codenote.net/en/posts/cross-platform-dev-tools-comparison-2026); [Source](https://jonesconsortium.com/cross-platform-framework-benchmark)

### Inferences
- Rust's position is best captured via Tauri (desktop web-tech UI) or eframe (native immediate GUI): both avoid shipping a language runtime, giving small binaries and fast starts comparable to or better than Flutter/RN, but Rust lacks a first-party shared mobile UI toolkit — UI must be native (SwiftUI/Kotlin Compose) consuming shared Rust logic via FFI, so mobile code sharing is logic-only, unlike Flutter/RN single-UI.
- Electron's bundled Chromium explains its size/memory penalty; Tauri/wry's system-WebView model explains its small footprint; Flutter's engine init explains its slower desktop cold start despite small app size.
- No direct Rust-vs-native Kotlin/Swift iOS/Android end-to-end benchmark with comparable UI exists in sources reviewed; all Rust mobile figures are logic-library packaging, not full apps.

### Gaps
- No direct Rust desktop (eframe/tauri) vs Electron/Flutter binary size and startup numbers beyond the Tauri comparisons above; eframe-specific figures are absent.
- No Rust mobile (cargo-apk/xbuild + native UI) full-app size or startup benchmark found; all cited mobile numbers are Flutter/RN/KMP.
- Code-sharing percentage for Rust across desktop/mobile/web not quantified anywhere in sources reviewed.
- All performance figures are single-machine/single-app benchmarks with stated caveats; treat as indicative, not universal.

---
## Source inventory (all cited above)

1. egui crates.io — https://crates.io/crates/egui
2. eframe crates.io — https://crates.io/crates/eframe
3. eframe README (GitHub) — https://github.com/emilk/egui/blob/main/crates/eframe/README.md
4. docs.rs eframe App trait — https://docs.rs/eframe/latest/eframe/trait.App.html
5. docs.rs eframe crate — https://docs.rs/eframe/latest/eframe
6. eframe tutorial ch01 — https://danpokhrel.github.io/tutorial/ch01-what-is-eframe.html
7. eframe tutorial ch03 — https://danpokhrel.github.io/tutorial/ch03-first-window.html
8. cargo-apk GitHub — https://github.com/rust-mobile/cargo-apk
9. cargo-apk README — https://github.com/rust-mobile/cargo-apk/blob/main/cargo-apk/README.md
10. cargo-apk crates.io — https://crates.io/crates/cargo-apk
11. cargo-apk DeepWiki building APKs — https://deepwiki.com/rust-mobile/cargo-apk/5.2-building-apks
12. cargo-apk DeepWiki user guide — https://deepwiki.com/rust-mobile/cargo-apk/5-user-guide
13. rust-android-gradle — https://github.com/mozilla/rust-android-gradle
14. wry docs.rs — https://docs.rs/wry
15. wry crates.io — https://crates.io/crates/wry
16. wry lib.rs (GitHub) — https://github.com/tauri-apps/wry/blob/dev/src/lib.rs
17. wry Cargo.toml — https://github.com/tauri-apps/wry/blob/dev/Cargo.toml
18. wry DeepWiki platform implementations — https://deepwiki.com/tauri-apps/wry/3-platform-implementations
19. tauri GitHub — https://github.com/tauri-apps/tauri
20. Tauri webview runtime (v3) — https://v3.tauri.app/develop/webview-runtime
21. cargo-xcode docs.rs — https://docs.rs/crate/cargo-xcode/latest/source/README.md
22. cargo-xcode lib.rs — https://lib.rs/crates/cargo-xcode
23. cargo-xcode-build-rs docs.rs — https://docs.rs/cargo-xcode-build-rs/latest/cargo_xcode_build_rs
24. cargo-xcode-build-rs lib.rs — https://lib.rs/crates/cargo-xcode-build-rs
25. rustc platform support — https://doc.rust-lang.org/stable/rustc/platform-support.html
26. rustc apple-ios targets — https://doc.rust-lang.org/stable/rustc/platform-support/apple-ios.html
27. rustup cross-compilation — https://rust-lang.github.io/rustup/cross-compilation.html
28. matrix-rust-sdk apple bindings — https://github.com/matrix-org/matrix-rust-sdk/blob/main/bindings/apple/README.md
29. multiplatform Rust on iOS (substack) — https://mobilesystemdesign.substack.com/p/multiplatform-with-rust-on-ios-2c4
30. cargo-xcodebuild reddit — https://www.reddit.com/r/rust/comments/s0222w/introducing_cargoxcodebuild_helps_cargo_build_and
31. Rust ownership book — https://doc.rust-lang.org/stable/book/ch04-01-what-is-ownership.html
32. Rust borrowing book — https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html
33. Rust lifetimes book — https://doc.rust-lang.org/stable/book/ch10-03-lifetime-syntax.html
34. Rust std::cell — https://doc.rust-lang.org/std/cell
35. Rust unsafe book — https://doc.rust-lang.org/stable/book/ch19-01-unsafe-rust.html
36. Rustonomicon ownership — https://doc.rust-lang.org/nomicon/ownership.html
37. rustc-dev-guide borrow checker — https://rustc-dev-guide.rust-lang.org/borrow_check.html
38. desktop-framework-benchmark GitHub — https://github.com/adarSonmez/desktop-framework-benchmark
39. Medium six-frameworks article — https://medium.com/@adarsonmez/i-built-the-same-desktop-app-six-times-heres-what-each-framework-really-costs-970aa493441b
40. johal.in Tauri/Electron/Flutter 2026 — https://www.johal.in/we-tested-2026-desktop-app-frameworks-tauri-20-tested
41. codenote cross-platform comparison 2026 — https://codenote.net/en/posts/cross-platform-dev-tools-comparison-2026
42. jones consortium benchmark — https://jonesconsortium.com/cross-platform-framework-benchmark
43. ACM mobile frameworks study — https://dl.acm.org/doi/10.1145/3590837.3590897