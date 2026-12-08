![Oxywall Logo](assets/Oxywall_dark.png)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE.txt)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)
# Oxywall
## Rust terminal wallpaper downloader
---
## Languages supported
- English
- Français
---
## Platforms
|| Android | Linux x64 | Windows x64 |
|---|:---:|:---:|:---:|
| Oxywall | ✅ | ✅ | ✅ |
---
## Building from source
### Linux Arm
- cargo build --target=aarch64-unknown-linux-gnu
### Linux x64, Windows
- cargo build
### Android (arm64, Android 11+)
Requires the Android SDK, the NDK and a release keystore.

```powershell
rustup target add aarch64-linux-android
cargo install cargo-apk2 --locked
$env:CARGO_APK_RELEASE_KEYSTORE = "C:\path\to\oxywall.jks"
$env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD = "password"
cargo apk2 build --release --lib
```

The CI uses the `ANDROID_KEYSTORE` (base64) and `ANDROID_STORE_PASSWORD` repository secrets.
---
## Quick Start

1. Download the latest release from [Releases](../../releases)
2. Run the app
3. Enter your API keys, or load a .env file (desktop):
- PEXELS_API_KEY
- PIXABAY_API_KEY
- UNSPLASH_API_KEY

On Android, wallpapers are saved in `Pictures/Oxywall`, which requires the "All files access" permission.

Request limits per API are set in the Config tab (defaults: Pexels 200/h, Unsplash 50/h, Pixabay 100/min).

4. There are categories and subcategories that rotate
5. It will donwload in 1920*1080 p or 3840**2160p
6. Enjoy !
---
## License

This project is licensed under the GNU General Public License v3.0 — see Licenses.md for details.

---
# Roadmap

## 🟢 IN PROGRESS
## 🟡 NEXT
- WinGet release
## 🔵 LATER
- ci:  
  - Automate WinGet updates through CI pull requests