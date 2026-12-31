<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/Oxywall_dark.png">
    <img src="assets/Oxywall_light.png" alt="Oxywall" width="420">
  </picture>
</p>

<h3 align="center">Rust portable GUI wallpaper downloader</h3>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_ci.yaml"><img src="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_ci.yaml/badge.svg" alt="CI"></a>
  <a href="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_fuzz.yaml"><img src="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_fuzz.yaml/badge.svg" alt="Fuzz"></a>
  <a href="https://github.com/Promethyxx/Oxywall/actions/workflows/oxywall_coverage_and_scorecard.yaml"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fraw.githubusercontent.com%2FPromethyxx%2FOxywall%2Fbadges%2Fcoverage.json" alt="Coverage"></a>
  <a href="https://www.bestpractices.dev/projects/18477"><img src="https://www.bestpractices.dev/projects/18477/badge" alt="OpenSSF Best Practices"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/Promethyxx/Oxywall"><img src="https://api.scorecard.dev/projects/github.com/Promethyxx/Oxywall/badge" alt="OpenSSF Scorecard"></a>
</p>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxywall/releases"><img src="https://img.shields.io/github/v/release/Promethyxx/Oxywall" alt="Release"></a>
  <a href="https://github.com/Promethyxx/Oxywall/releases"><img src="https://img.shields.io/badge/platforms-Android%20%7C%20Linux%20%7C%20macOS%20%7C%20Windows-lightgrey" alt="Platforms"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FPromethyxx%2FOxywall%2FHEAD%2FCargo.toml&query=%24.package%5B%27rust-version%27%5D&suffix=%2B&label=rust&color=orange" alt="Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue.svg" alt="License"></a>
</p>

<p align="center">
  <a href="https://github.com/Promethyxx/Oxywall/issues"><img src="https://img.shields.io/badge/testers-wanted-brightgreen" alt="Testers wanted"></a>
</p>

<details>
<summary><b>Languages</b> (28)</summary>
<br>
<table align="center">
  <tr>
    <td align="center">English</td>
    <td align="center">Français</td>
    <td align="center">Deutsch</td>
    <td align="center">Español</td>
    <td align="center">Italiano</td>
  </tr>
  <tr>
    <td align="center">Nederlands</td>
    <td align="center">Polski</td>
    <td align="center">Português</td>
    <td align="center">Türkçe</td>
    <td align="center">Русский</td>
  </tr>
  <tr>
    <td align="center">Українська</td>
    <td align="center">中文</td>
    <td align="center">日本語</td>
    <td align="center">한국어</td>
    <td align="center">Tiếng Việt</td>
  </tr>
  <tr>
    <td align="center">Bahasa Indonesia</td>
    <td align="center">Tagalog</td>
    <td align="center">Hausa</td>
    <td align="center">Kiswahili</td>
    <td align="center">Naijá</td>
  </tr>
  <tr>
    <td align="center">Slovenščina</td>
    <td align="center">አማርኛ</td>
    <td align="center">বাংলা</td>
    <td align="center">हिन्दी</td>
    <td align="center">मराठी</td>
  </tr>
  <tr>
    <td align="center">தமிழ்</td>
    <td align="center">తెలుగు</td>
    <td align="center">ไทย</td>
  </tr>
</table>
</details>

Roadmap: [ROADMAP.MD](ROADMAP.MD)

Docs: [Usage](docs/USAGE.md) · [Configuration](docs/CONFIGURATION.md) · [Sources](docs/SOURCES.md) · Build: [BUILD.md](BUILD.md) · Privacy: [PRIVACY.md](PRIVACY.md)

## Screenshots

<p align="center">
  <img src="assets/screenshots/Oxywall_en_1.png" alt="Download tab, dark theme" width="49%">
</p>
<p align="center">
  <img src="assets/screenshots/Oxywall_en_2.png" alt="Themes tab, light theme" width="49%">
</p>
<p align="center">
  <img src="assets/screenshots/Oxywall_en_3.png" alt="Config tab, dark theme" width="49%">
</p>

## Features

- Wallpapers from 13 sources: Pexels, Unsplash, Pixabay, Wallhaven, Alpha Coders, Flickr (openly licensed photos only), Openverse, Wikimedia Commons, NASA and the Cleveland Museum of Art (open access), plus the Bing daily, NASA APOD and Wikimedia picture of the day
- Sources enabled one by one, seven of them work without an API key
- 15 built-in themes with 12 sub-themes each, plus your own themes and keywords
- Screen resolutions detected and ticked automatically (desktop)
- Sizes: 15 presets across 16/9, 16/10, 21/9, 32/9 and 3/2, or a custom size. Only pictures of exactly a selected size are downloaded, saved untouched as JPEG, PNG or JPEG XL
- Adjustable request limits per source
- Images already downloaded are skipped
- Set downloaded images as wallpaper, one per screen (Windows, macOS, KDE, GNOME), or one through the desktop portal with Flatpak
- Gallery of the downloaded pictures, to delete them or set one as wallpaper
- Optional storage limit that removes the oldest downloads
- Wallpaper rotation every few minutes, hours or days, from the downloads or any folder (a live wallpaper on Android)
- Light and dark themes
- 28 languages, with an automatic option that follows the system language

## Quick Start

1. Download the latest release from [Releases](https://github.com/Promethyxx/Oxywall/releases)

   On Windows, Oxywall is also on the Microsoft Store: `winget install Oxywall --source msstore`

   On Windows, Oxywall can also be installed with [Scoop](https://scoop.sh):

   ```powershell
   scoop bucket add promethyxx https://github.com/Promethyxx/scoop-bucket
   scoop install promethyxx/oxywall
   ```

2. Run the app
3. In the Config tab, enable the sources you want and enter their API keys, or load a .env file (desktop):
- PEXELS_API_KEY
- UNSPLASH_API_KEY
- PIXABAY_API_KEY
- WALLHAVEN_API_KEY (optional)
- ALPHACODERS_API_KEY
- FLICKR_API_KEY
- NASA_API_KEY (optional, APOD)

Openverse, Wikimedia Commons, NASA and the Cleveland Museum of Art need no key.

On Android, wallpapers are saved in `Pictures/Oxywall`. No storage permission is required.

Request limits are set per source in the Config tab (defaults: Pexels 200/h, Unsplash 50/h, Pixabay 100/min, Wallhaven 45/min, Alpha Coders 30/min, Flickr 1000/h, Openverse 60/h, Wikimedia Commons, NASA, Cleveland, Bing and the picture of the day 500/h, APOD 30/h).

4. In the Themes tab, check the sub-themes you want to search
5. In the Download tab, choose your sizes and press Get

Wallpapers are saved in one folder per sub-theme. See [docs/USAGE.md](docs/USAGE.md) for how it works and [docs/CONFIGURATION.md](docs/CONFIGURATION.md) for all settings.

---