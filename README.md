![Oxywall Logo](assets/Oxywall_dark.png)
[![License](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE.MD)
[![Rust](https://img.shields.io/badge/rust-2024%20edition-orange.svg)](https://www.rust-lang.org/)
# Oxywall
## Rust portable GUI wallpaper downloader
---
- **Platforms:** `Android` · `Linux x64` · `Windows x64`
- **Languages:** English · French

---
Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)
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
5. It downloads in 1920×1080 or 3840×2160
6. Enjoy !
---
## License

This project is licensed under the GNU General Public License v3.0 — see [LICENSE.MD](LICENSE.MD) for details.

---
# Roadmap

## 🟢 IN PROGRESS
## 🟡 NEXT
- MS Store release
- WinGet release
### feat:
- Ability to register additional APIs
### chore:
- Add languages: Portuguese, Spanish, German, Dutch, Italian, Arabic, Turkish, Mandarin, Korean, Russian, Japanese, Hindi, Polish, Ukrainian
## 🔵 LATER
### ci:
- Automate WinGet, MS Store updates through CI
---
