# Phone apps

The Android and iPhone apps use the same Rust core and the same pages as the computer app. This folder holds the
small native shells around them and the scripts that build them on Windows. No Mac is needed.

| Path | What it is |
| ---- | ---------- |
| `android/` | Android shell (Java, JNI) and resources |
| `ios/` | iPhone and iPad shell (Objective-C) |
| `host/` | The page-side glue each shell loads (`android.js`, `ios.js`, `browser.js`) |
| `core/` | `tansu.h`, the C interface of the Rust core |
| `setup-tools.ps1` | Downloads the build tools once (about 1.1 GB) into `~\tansu-tools` |
| `build-android.ps1` | Builds a signed `.apk` into `out/` |
| `build-ios.ps1` | Builds an unsigned `.ipa` into `out/` (SideStore signs it on the phone) |
| `common.ps1` | Shared helpers for the scripts |
| `out/` | Build results (not in Git) |

Install steps, from the first install to the first sync, are in the
[manual](../docs/manual/tansu-mobile-manual.tex).

The Android signing key is created in `~\.tansu` on first build. Keep it: every update must be signed with the
same key to install over the old one. It is never stored in this repo.
