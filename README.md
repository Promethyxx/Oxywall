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
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License"></a>
  <a href="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_check.yaml"><img src="https://img.shields.io/github/actions/workflow/status/Promethyxx/Oxywall/oxywall_check.yaml?label=checks" alt="Checks"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" alt="Rust"></a>
</p>

- **Platforms:** `Android` · `Linux x64` · `macOS ARM64` · `Windows x64`
- **Languages:** 中文 · Nederlands · English · Français · Deutsch · Hausa · Bahasa Indonesia · Italiano · 日本語 · 한국어 · Naijá · Polski · Português · Русский · Español · Kiswahili · Tagalog · Türkçe · Українська · Tiếng Việt

Docs: [Usage](docs/USAGE.md) · [Configuration](docs/CONFIGURATION.md) · [Sources](docs/SOURCES.md) · Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)

## Screenshots

<p align="center">
  <img src="assets/screenshots/oxywall_light_1.png" alt="Themes, light theme" width="49%">
</p>

## Features

- Wallpapers from 10 sources: Pexels, Unsplash, Pixabay, Wallhaven, Wallpaper Abyss, Flickr (openly licensed photos only), Openverse, Wikimedia Commons, NASA and the Cleveland Museum of Art (open access)
- Sources enabled one by one, four of them work without an API key
- 15 built-in themes with 12 sub-themes each, plus your own themes and keywords
- Sizes: 15 presets across 16/9, 16/10, 21/9, 32/9 and 3/2, or a custom size, with an option to keep only originals of the exact size (no crop or resize)
- Adjustable request limits per source
- Images already downloaded are skipped
- Light and dark themes
- 20 languages, with an automatic option that follows the system language

## Quick Start

1. Download the latest release from [Releases](https://github.com/Promethyxx/Oxywall/releases)
2. Run the app
3. In the Config tab, enable the sources you want and enter their API keys, or load a .env file (desktop):
- PEXELS_API_KEY
- UNSPLASH_API_KEY
- PIXABAY_API_KEY
- WALLHAVEN_API_KEY (optional)
- ALPHACODERS_API_KEY
- FLICKR_API_KEY

Openverse, Wikimedia Commons, NASA and the Cleveland Museum of Art need no key.

On Android, wallpapers are saved in `Pictures/Oxywall`. No storage permission is required.

Request limits are set per source in the Config tab (defaults: Pexels 200/h, Unsplash 50/h, Pixabay 100/min, Wallhaven 45/min, Wallpaper Abyss 30/min, Flickr 1000/h, Openverse 60/h, Wikimedia Commons, NASA and Cleveland 500/h).

4. In the Themes tab, check the sub-themes you want to search
5. In the Download tab, choose your sizes and press Get

Wallpapers are saved in one folder per sub-theme. See [docs/USAGE.md](docs/USAGE.md) for how it works and [docs/CONFIGURATION.md](docs/CONFIGURATION.md) for all settings.

---