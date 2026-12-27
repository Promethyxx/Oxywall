# Configuration

Everything is configured from the app. Settings are saved automatically when you change them. The files below are documented so you can back them up, move them, or edit them by hand while the app is closed.

## Where files are stored

### Desktop (Windows, Linux, macOS)

Oxywall is portable. If the folder containing the executable is writable, everything lives next to it:

| What | Location |
| --- | --- |
| Settings folder | `oxywall_config/` next to the executable |
| Default output folder | `wallpapers/` next to the executable |

Otherwise (Microsoft Store, Flatpak, `Program Files`…), the platform defaults are used:

| What | Location |
| --- | --- |
| Settings folder | `oxywall` in your local application data folder (for example `%LOCALAPPDATA%\oxywall` on Windows, `~/.local/share/oxywall` on Linux) |
| Default output folder | `Oxywall` in your Pictures folder |

You can change the output folder at any time in the Download tab.

### Android

| What | Location |
| --- | --- |
| Settings folder | `oxywall_config/` in the app's private storage |
| Output folder | `Pictures/Oxywall` (fixed). No storage permission is required. |

### Files in the settings folder

| File | Content |
| --- | --- |
| `config.json` | Application settings, see below |
| `themes.json` | Your themes and sub-themes, see below |
| `usage.json` | Timestamps of recent search requests, used to enforce the request limits across runs |
| `.env` | API keys (Android only, written automatically) |
| `downloaded.txt` | IDs of already downloaded images (Android only) |
| `rotation.log` | Errors of the scheduled rotation |
| `rejected.txt` | Images whose real size did not match, so they are not downloaded again |
| `themes.invalid.json` | Copy of an unreadable `themes.json`, created when needed |
| `config.invalid.json` | Copy of an unreadable `config.json`, created when needed |

On desktop, `downloaded.txt` is kept in the output folder, next to the wallpaper folders. Delete it, or remove lines from it, to download images again. On Android it is kept in the settings folder (an existing one in the output folder is copied there once).

## API keys

| Source | Variable | Key |
| --- | --- | --- |
| Pexels | `PEXELS_API_KEY` | required |
| Unsplash | `UNSPLASH_API_KEY` | required |
| Pixabay | `PIXABAY_API_KEY` | required |
| Wallhaven | `WALLHAVEN_API_KEY` | optional |
| Alpha Coders | `ALPHACODERS_API_KEY` | required |
| Flickr | `FLICKR_API_KEY` | required |
| Openverse, Wikimedia Commons, NASA, Cleveland Museum of Art, Bing daily, Wikimedia picture of the day | none | not needed |
| NASA APOD | `NASA_API_KEY` | optional (`DEMO_KEY` otherwise) |

Keys are entered in the Config tab. The fields are masked.

### Desktop

Keys are stored in the system keyring (Credential Manager on Windows, Keychain on macOS, Secret Service on Linux) when you leave a key field. At startup, keys in the keyring replace the environment variables above.

**Browse…** imports a `.env` file into the keyring. A `.env` file selected with an earlier version is imported at the next start. The file is left in place and no longer read, so you can delete it. **Save .env…** exports the keys to a file, keeping its other lines.

Without a keyring, keys come from the environment variables, then from the `.env` file whose path is saved in the settings, and **Save .env…** or **Update .env…** writes them there.

The `.env` format is one `NAME=value` per line. Empty lines and lines starting with `#` are ignored, and surrounding quotes are removed:

```
PEXELS_API_KEY=your_key_here
UNSPLASH_API_KEY="your_key_here"
WALLHAVEN_API_KEY=
```

Unknown variables are ignored. A `.env` file holds the keys in plain text, so keep it private.

### Android

Type or paste (**📋 Paste**) each key in the Config tab. Keys are saved automatically to `.env` in the app's private storage when you leave the field.

## Sources and request limits

In the Config tab, each source has a checkbox, its key field, and a request limit.

- Pexels, Unsplash and Pixabay are enabled by default, the others are disabled. A source with a required key but no key is ignored.
- The limit is the maximum number of **search requests** per window. Image downloads are not counted. The window is one minute for Pixabay, Wallhaven and Alpha Coders, and one hour for the other sources. The window slides, and counters survive restarts through `usage.json`.
- Limits can be set from 1 to 100000. Defaults match what each service typically allows:

| Source | Default limit |
| --- | --- |
| Pexels | 200 / hour |
| Unsplash | 50 / hour |
| Pixabay | 100 / minute |
| Wallhaven | 45 / minute |
| Alpha Coders | 30 / minute |
| Flickr | 1000 / hour |
| Openverse | 60 / hour |
| Wikimedia Commons | 500 / hour |
| NASA | 500 / hour |
| Cleveland Museum of Art | 500 / hour |
| Bing daily | 500 / hour |
| NASA APOD | 30 / hour |
| Wikimedia picture of the day | 500 / hour |

Check the terms of your own account with each service: if your quota is different, adjust the value here. Per-source details are in [SOURCES.md](SOURCES.md).

## Sizes

Sizes are selected in the Download tab. Presets by aspect ratio:

| Ratio | Presets |
| --- | --- |
| 16/9 | 1920×1080, 2560×1440, 3840×2160 |
| 16/10 | 1920×1200, 2560×1600, 3840×2400 |
| 21/9 | 2560×1080, 3440×1440, 5120×2160 |
| 32/9 | 3840×1080, 5120×1440, 7680×2160 |
| 3/2 | 2160×1440, 3000×2000, 3840×2560 |

The default selection is 1920×1080 and 3840×2160. **Custom** adds one more size, between 320 and 15360 pixels per side (3440×1440 by default). Only pictures of exactly a selected size are downloaded, see [USAGE.md](USAGE.md#how-images-are-matched-to-your-sizes).

## Language

The Config tab offers 20 languages and an **Automatic** option, which follows the system language at each start and falls back to English when the system language is not supported.

## `config.json`

Written by the app, all fields are optional and fall back to defaults when missing.

| Field | Content |
| --- | --- |
| `output_dir` | Output folder (desktop) |
| `env_path` | Path of the `.env` file to load at startup (desktop) |
| `sizes.selected` | List of `[width, height]` pairs |
| `sizes.custom`, `sizes.custom_width`, `sizes.custom_height` | Custom size switch and dimensions |
| `language`, `lang_auto` | Language and automatic detection |
| `limits` | Request limit per source ID |
| `sources` | Enabled state per source ID |
| `light_theme` | Light theme instead of the dark one |

Rotation settings are saved in `config.json` under `rotation`, and the pictures already shown in `rotation.json`.

Source IDs: `pexels`, `unsplash`, `pixabay`, `wallhaven`, `alphacoders`, `flickr`, `openverse`, `wikimedia`, `nasa`, `cleveland`, `bing`, `apod`, `potd`.

If the file is missing, defaults are used. If it cannot be parsed, defaults are used, a copy is kept as `config.invalid.json` and the error is shown in the log.

## `themes.json`

A list of themes, each with its sub-themes. `enabled` is the check mark, and the sub-theme `name` is the search query:

```json
[
  {
    "name": "my wallpapers",
    "subs": [
      { "name": "foggy lighthouse", "enabled": true },
      { "name": "red desert road", "enabled": false }
    ]
  }
]
```

A missing `enabled` counts as unchecked. A leading byte order mark is accepted. When the file cannot be parsed, Oxywall loads the default themes, keeps a copy of the broken file as `themes.invalid.json` and shows the error in the log. The next change you make in the Themes tab overwrites `themes.json`, so repair the copy before that if you want to keep it.

## Resetting

Close the app and delete `config.json` (settings), `themes.json` (themes), `usage.json` (request counters) or `downloaded.txt` (download history) as needed. To remove everything, see [PRIVACY.md](../PRIVACY.md#deleting-your-data).
