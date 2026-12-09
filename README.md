<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/Oxywall_dark.png">
    <img src="assets/Oxywall_light.png" alt="Oxywall" width="320">
  </picture>
</p>

<h3 align="center">Rust portable GUI wallpaper downloader</h3>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxywall/releases"><img src="https://img.shields.io/github/v/release/Promethyxx/Oxywall" alt="Release"></a>
  <a href="https://github.com/Promethyxx/Oxywall/releases"><img src="https://img.shields.io/github/downloads/Promethyxx/Oxywall/total" alt="Downloads"></a>
  <a href="LICENSE.MD"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" alt="Rust"></a>
</p>

- **Platforms:** `Android` · `Linux x64` · `Windows x64`
- **Languages:** English · French

Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)

## Screenshots

<p align="center">
  <img src="assets/screenshots/oxywall_light_1.png" alt="Themes, light theme" width="49%">
</p>

## Features

- Wallpapers from Pexels, Unsplash and Pixabay
- Themes and sub-themes that rotate, with your own themes
- Sizes: 1920×1080, 2560×1440, 3840×2160 or custom, with an option to keep only originals of the exact size (no crop or resize)
- Adjustable request limits per API
- Images already downloaded are skipped
- Light and dark themes

## Quick Start

1. Download the latest release from [Releases](https://github.com/Promethyxx/Oxywall/releases)
2. Run the app
3. Enter your API keys, or load a .env file (desktop):
- PEXELS_API_KEY
- PIXABAY_API_KEY
- UNSPLASH_API_KEY

On Android, wallpapers are saved in `Pictures/Oxywall`, which requires the "All files access" permission.

Request limits per API are set in the Config tab (defaults: Pexels 200/h, Unsplash 50/h, Pixabay 100/min).

4. There are categories and subcategories that rotate
5. Choose your sizes: 1920×1080, 2560×1440, 3840×2160 or a custom one
6. Enjoy !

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
