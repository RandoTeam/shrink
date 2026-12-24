# Shrink — photo & video converter for Android

[Русский](README.md) · **English** · [GitHub](https://github.com/RandoTeam/shrink)

![Android 14+](https://img.shields.io/badge/Android-14%2B%20%2F%2017-3DDC84?logo=android&logoColor=white)
![Kotlin](https://img.shields.io/badge/Kotlin-2.5-7F52FF?logo=kotlin&logoColor=white)
![Jetpack Compose](https://img.shields.io/badge/Jetpack%20Compose-Material%203-4285F4?logo=jetpackcompose&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![UniFFI](https://img.shields.io/badge/UniFFI-0.33-000000?logo=rust&logoColor=white)
![Offline](https://img.shields.io/badge/Offline-no%20network-2EA44F)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)

<p align="center">
  <img src="docs/images/00-icon-preview.png" width="160" alt="Shrink app icon">
</p>

**Shrink** reduces a photo and video collection on a phone or tablet without lowering resolution or visibly degrading quality. A Rust core discovers media through MediaStore/SAF, filters by type, date, size, folder and format, reports real device storage, estimates output size, converts photos to **JPEG XL / AVIF / WebP / JPEG / PNG** (HEIC encoding returns `Unsupported` in this build because no compatible non-GPL HEVC encoder is bundled) and videos to **AV1 (SVT-AV1 / libaom)** with grain, sharpening, denoise, deband and 10-bit support, compares before/after, and writes outputs while mirroring the source folder structure. Sources stay in place by default; deletion happens only after post-probe verification and an explicit user decision (trash or permanent, optionally by type/folder).

- Package: `dev.randoteam.shrink` · minSdk 34 (Android 14) · targetSdk 37 (Android 17)
- UI: Kotlin + Jetpack Compose + Material 3 Expressive (light/dark/dynamic color, RU/EN)
- Core: Rust 2024 workspace crates, UniFFI, FFmpeg codecs
- All processing is local; no network or telemetry.

## Features

- **Library and discovery:** MediaStore/SAF scanning, filters by type, date, size, folder and format, sorting, saved selection and selection basket; adaptive phone/tablet layout (two-pane at ≥840dp).
- **Storage and estimation:** real storage statistics, calibrated size estimates for photos and videos, power modes, SoC/RAM-aware tuning, thermal policy and smart photo flow.
- **Photos:** JPEG XL, AVIF, WebP, JPEG, PNG; preserves ICC/EXIF/XMP/GPS metadata, alpha, animations and Ultra HDR/ProXDR gain maps where the target format supports them. HEIC output is a typed `Unsupported` error (no non-GPL HEVC encoder is bundled).
- **Videos:** AV1 via SVT-AV1/libaom, filters (grain, sharpening, denoise, deband), 10-bit, audio copy/Opus/AAC, tracks, subtitles, chapters, cover art, HDR10/HLG, HDR10+/DV policy, 360 and spatial metadata.
- **No silent feature loss:** the `shrink-core` feature matrix distinguishes `Lossless`/`Convertible`/`Incompatible`; an incompatible feature under `Preserve` blocks the run until a compatible format, explicit `Remove`, or file exclusion is chosen. The UI shows “N of M” files with a feature.
- **Queue and recovery:** `mediaProcessing` foreground service, notification progress/actions, pause/resume, Room history and persistent job queue; `onTimeout` records `fgs_timeout` and clears the queue/staging.
- **Output layout and publishing:** `MirrorSource` by default, plus `Flat`, `ByMediaType`, `CustomRules` with priorities and folder-tree preview; atomic publishing through MediaStore `IS_PENDING` and SAF `.shrink-part` → rename.
- **Before/after comparison:** shutter, 400% zoom and pan for photos; synchronized Media3 playback, seek and ±100 ms step for videos; PSNR/SSIM/MAD metrics from Rust.
- **Safe cleanup:** only verified post-probe successes, only after explicit confirmation; Live Photo companions are handled separately; partial failures are never reported as success.
- **UI:** Material 3 Expressive, light/dark/dynamic theme, full RU/EN localization, TalkBack semantics, WCAG AA contrast, ≥48dp touch targets and reduced motion.

## Screenshots

These are **baseline Roborazzi/Robolectric UI renders**, not photos taken on a physical device. They are checked by automated screenshot tests and will be updated as the UI evolves; provenance and the update command are documented in [docs/images/README.md](docs/images/README.md).

<table>
<tr>
<td align="center"><img src="docs/images/01-onboarding.png" width="240" alt="Onboarding"><br><sub>Onboarding</sub></td>
<td align="center"><img src="docs/images/02-access-setup.png" width="240" alt="Access setup"><br><sub>Access setup</sub></td>
<td align="center"><img src="docs/images/03-home-light.png" width="240" alt="Home, light theme"><br><sub>Home</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/04-home-dark.png" width="240" alt="Home, dark theme"><br><sub>Dark theme</sub></td>
<td align="center"><img src="docs/images/05-home-english.png" width="240" alt="English locale"><br><sub>English UI</sub></td>
<td align="center"><img src="docs/images/06-library-selection.png" width="240" alt="Library with selected files"><br><sub>Library and selection</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/07-library-tablet-two-pane.png" width="240" alt="Tablet two-pane library layout"><br><sub>Tablet two-pane</sub></td>
<td align="center"><img src="docs/images/08-layout-panel.png" width="240" alt="Output layout panel"><br><sub>Output layout</sub></td>
<td align="center"><img src="docs/images/09-features-blocked.png" width="240" alt="Incompatible features blocked under Preserve"><br><sub>Feature blocking</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/10-progress-paused.png" width="240" alt="Conversion progress paused"><br><sub>Paused conversion</sub></td>
<td align="center"><img src="docs/images/11-result-completed.png" width="240" alt="Completed result"><br><sub>Result</sub></td>
<td align="center"><img src="docs/images/12-history-partial.png" width="240" alt="Partially completed history, dark theme"><br><sub>History</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/13-cleanup-dialog.png" width="240" alt="Safe source cleanup dialog"><br><sub>Source cleanup</sub></td>
<td align="center"><img src="docs/images/14-compare-shutter.png" width="240" alt="Before/after photo comparison with shutter and zoom"><br><sub>Photo comparison</sub></td>
<td align="center"><img src="docs/images/15-compare-metrics.png" width="240" alt="Quality metrics, dark theme"><br><sub>Quality metrics</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/16-soc-panel.png" width="240" alt="SoC and recommendation panel"><br><sub>SoC recommendations</sub></td>
<td align="center"><img src="docs/images/17-licenses.png" width="240" alt="Licenses screen"><br><sub>Licenses</sub></td>
<td align="center"><img src="docs/images/18-home-tablet.png" width="240" alt="Wide home layout"><br><sub>Tablet layout</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/images/19-home-large-font.png" width="240" alt="200% large font"><br><sub>200% font scale</sub></td>
<td></td>
<td></td>
</tr>
</table>

## Formats and media features

| Category | Shrink support |
|---|---|
| Photo output | JPEG XL, AVIF, WebP, JPEG, PNG (HEIC encoding is `Unsupported`: no non-GPL HEVC encoder is bundled) |
| Video output | AV1 (SVT-AV1/libaom), MP4/MKV/WebM containers, audio copy/Opus/AAC, filters and 10-bit |
| Photo features | Ultra HDR/ProXDR gain maps and Motion Photo → JPEG; animation → GIF/WebP/APNG (alpha supported); ICC/EXIF/XMP/GPS |
| Video features | HDR10/HLG, HDR10+/DV policy, 360/spatial metadata, multiple audio tracks, subtitles, chapters, cover art |
| Incompatible combinations | gain maps/animations in AVIF/JXL, Motion Photo in HEIC and similar pairs → `Incompatible`; under `Preserve` the run is blocked until a compatible format/`Remove`/file exclusion is chosen |

Detailed matrices live in [docs/format-matrix.md](docs/format-matrix.md) and [docs/features.md](docs/features.md).

## Architecture

```
app/            Android app: Kotlin, Jetpack Compose, MediaStore/SAF, Room, Media3, Coil
core/           Rust workspace: shrink-core, shrink-estimate, shrink-pipeline,
                shrink-image, shrink-video, shrink-native, shrink-ffi, shrink-cli, xtask
native/         Pinned codec/FFmpeg source versions and build scripts (host + Android NDK)
design/icon/    Blender icon scene, export and verification
docs/           Architecture, ADRs, pipeline, verification, format matrix, features, layout
scripts/        Build, checks, verify-all.sh, release UI E2E, benchmarks
.opencode/      Project plan and Rust skill
```

Domain rules (filters, estimates, feature matrix, layout) live in Rust crates; Kotlin calls them through `CoreBridge`/UniFFI without duplicating business logic. See [docs/pipeline.md](docs/pipeline.md), [docs/ffi-contract.md](docs/ffi-contract.md) and the 5 ADRs in [docs/adr/](docs/adr/).

## Build

Prerequisites: JDK 21, Rust 1.100+ with Android targets (`aarch64-linux-android`, `x86_64-linux-android`), Android SDK with `platforms;android-37.0`, `build-tools;37.0.0`, `ndk;29.0.14206865`, and emulator image `system-images;android-37.0;google_apis;x86_64`.

```bash
# host codecs, calibration and Rust tests
bash native/scripts/build-host.sh
bash scripts/verify-rust.sh

# native libraries and Android core
bash native/scripts/build-android.sh
bash native/scripts/build-image-libs.sh
bash scripts/build-android-core.sh
./gradlew :app:assembleDebug

# full verification on the API 37 emulator (release signing from external SHRINK_RELEASE_*)
bash scripts/emulator-up.sh
SHRINK_RELEASE_* bash scripts/verify-all.sh
bash scripts/emulator-down.sh
```

The release build uses R8/`shrinkResources`; signing is supplied only through the external `SHRINK_RELEASE_STORE_FILE`, `SHRINK_RELEASE_STORE_PASSWORD`, `SHRINK_RELEASE_KEY_ALIAS` and `SHRINK_RELEASE_KEY_PASSWORD` variables and never enters the repository. Details are in [docs/android17-compliance.md](docs/android17-compliance.md) and [docs/resource-hygiene.md](docs/resource-hygiene.md).

## Verification status (2026-12-24)

- **Rust:** 193 passed + 36 ignored; `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean; host matrices and calibration green. VMAF is `SKIPPED` because host FFmpeg has no `libvmaf`.
- **Android unit/Roborazzi:** 102 unit tests; 37 Roborazzi PNG baselines; `lintDebug`/`lintRelease` report 0 results.
- **Android instrumented (API 37 AVD):** 59 testcases: 58 passed, 1 skipped (`Photo Picker` — honest manual `Assume`), 0 failures; real MediaStore Trash cancel/confirm, SAF DocumentsUI and battery dialog paths are covered.
- **Release:** `check-release.sh` → `RELEASE OK`; `verify-release-ui.sh` → `RELEASE UI OK` — the release APK completed the UI flow and produced JPEG XL (`release-photo.jxl`) and 10-bit AV1 (`release-video.mp4`).
- **Full acceptance:** `SHRINK_RELEASE_* bash scripts/verify-all.sh` → `PASS` (`build/verification-report/status.txt=PASS`); localization — 673 EN/RU strings with zero Cyrillic Kotlin literals; documentation — 27 living docs and 5 ADRs; `check-resources.sh --expect-none` → `RESOURCES OK`.

The current evidence matrix and logs are in [docs/verification.md](docs/verification.md).

## Known limitations

- Verification ran on the API 37 emulator, **not on a physical device**. Real Snapdragon 8 Gen 3/Elite, thermal sensor and heating, 6-hour FGS `onTimeout`, OEM dialogs, Photo Picker, `/proc` budget and affinity require the manual checklist in [docs/device-checklist.md](docs/device-checklist.md); `scripts/benchmark-device.sh` prints `SKIPPED` without a device.
- Real HEIC/RAW fixtures via `SHRINK_HEIC_FIXTURE`/`SHRINK_RAW_FIXTURE` and physical HDR10+/DV/HLG files are not bundled or verified; HDR10 10-bit→AV1, GIF→WebP and PNG alpha→WebP/JPEG are automated.
- The Photo Picker instrumented scenario is marked `Assume` (flaky system UI on the emulator); Coil thumbnail loading and multitouch comparison gestures remain manual/partial items.
- HEIC encoding returns a typed `Unsupported`; incompatible feature combinations under `Preserve` are blocked instead of silently dropped.
- The app has no network, telemetry or ads; all processing is local.

## Documentation

- [docs/pipeline.md](docs/pipeline.md) — pipeline architecture and data flow
- [docs/verification.md](docs/verification.md) — verification levels and current results
- [docs/format-matrix.md](docs/format-matrix.md) — formats and feature compatibility matrix
- [docs/features.md](docs/features.md) — implemented capabilities and boundaries
- [docs/output-layout.md](docs/output-layout.md) — output layout rules
- [docs/permissions.md](docs/permissions.md) — permissions and scoped fallback
- [docs/design-system.md](docs/design-system.md) — theme, accessibility, adaptive layout
- [docs/notifications.md](docs/notifications.md) — FGS, notifications, queue and `onTimeout`
- [docs/android17-compliance.md](docs/android17-compliance.md) — Android 17, R8, release signing
- [docs/device-checklist.md](docs/device-checklist.md) — manual physical-device checklist
- [docs/licenses.md](docs/licenses.md) — third-party components and obligations
- [docs/images/README.md](docs/images/README.md) — baseline screenshot provenance
- [ROADMAP.md](ROADMAP.md) · [CHANGELOG.md](CHANGELOG.md) · [AGENTS.md](AGENTS.md)

## License

Project source code is licensed under **MIT** — see [LICENSE](LICENSE), `Copyright (c) 2026 RandoTeam`. Third-party components retain their own licenses (LGPL/BSD/Apache and others); the full list and obligations are in [docs/licenses.md](docs/licenses.md). FFmpeg is built with `--disable-gpl --disable-nonfree`, without GPL flags.
