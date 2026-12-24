# Using Oxywall

Oxywall searches wallpaper sources for the keywords you pick, keeps only the images that match your target sizes, and saves them in one folder per keyword. It has three tabs: **Download**, **Themes** and **Config**.

## First run

1. Open the **Config** tab and enter the API keys of the sources you want. Pexels, Unsplash and Pixabay are enabled by default and need a key. Wallpaper Abyss and Flickr need a key and are disabled by default. Wallhaven (key optional), Openverse, Wikimedia Commons, NASA and the Cleveland Museum of Art work without a key but are disabled by default, so tick them to use them. See [CONFIGURATION.md](CONFIGURATION.md#api-keys).
2. Open the **Themes** tab and check at least one sub-theme.
3. Open the **Download** tab, check at least one size, then press **Get**.

The **Get** button stays disabled, with a hint next to it, until at least one sub-theme is checked, one size is selected and one source is usable (enabled, and with its key when one is required).

## Tabs

### Download

- **Output folder**: where wallpapers are written. On desktop you can type a path or use **Browse…**. On Android it is fixed to `Pictures/Oxywall`.
- **Sizes**: tick any of the preset resolutions, grouped by aspect ratio (16/9, 16/10, 21/9, 32/9, 3/2), and/or a **Custom** size (width and height between 320 and 15360).
- On desktop, the resolution of each screen is ticked the first time it is seen (on a new install it replaces the default sizes). A resolution without a preset appears on the 🖥 line. Untick one and it stays unticked.
- **Only originals with this exact size (no crop or resize)**: keep only images that already have exactly one of the selected sizes.
- **Set as wallpaper** (desktop) applies the images you pick: one per screen, starting over when you pick fewer images than screens. On Windows, macOS and KDE each screen can get its own image; GNOME shows the first one everywhere. Other Linux desktops and the Flatpak package are not supported.
- **Get** starts the run, **Stop** cancels it after the current image. The log below shows each search, the number of results, and every saved file.

The line next to **Get** shows the number of checked sub-themes and the maximum number of search requests per source for the run (3 pages per sub-theme).

### Themes

Themes are groups of sub-themes. Only sub-themes are searched: each checked sub-theme is one search query, sent as is to every enabled source.

- Oxywall ships 15 themes with 12 sub-themes each. All are unchecked at first.
- Check or uncheck a whole theme, a single sub-theme, or everything at once.
- **New theme** adds an empty theme. Inside a theme, **New sub-theme (search words)** adds a checked sub-theme. Names are limited to 100 characters and duplicates (ignoring case) are rejected.
- **✖** removes a sub-theme, **Delete theme** removes a theme and its sub-themes.
- **Restore default themes** adds back any missing default theme or sub-theme. Your own themes, sub-themes and check marks are kept.

Duplicate queries across themes (ignoring case) are searched only once.

### Config

Language, `.env` file (desktop only), and the sources table: enable a source, enter its API key, set its request limit. See [CONFIGURATION.md](CONFIGURATION.md).

## Wallpaper rotation

In the **Config** tab (desktop), tick **Change every** and choose 1 to 59 minutes, 1 to 23 hours or 1 to 7 days. With days, the change happens at a fixed time, midnight by default (or as soon as the computer or phone is available again). Pictures come from the download folder, or from any folder you choose, sub-folders included (4 levels). Each screen gets a picture close to its shape, and none comes back before the others have been shown. The pictures themselves are not modified.

Rotation works with the app closed: Oxywall registers itself with Task Scheduler (Windows), a systemd user timer (Linux) or a LaunchAgent (macOS), which runs `Oxywall --rotate`. If you move the executable, untick and tick the box again. Untick it before deleting Oxywall.

### On Android

In the **Config** tab, choose the interval and, if you want other pictures than the downloads, a folder. Press **Enable the live wallpaper** and confirm in the system screen: the live wallpaper then changes the picture by itself, when the screen is on or as soon as it comes back on. **Set as wallpaper** applies a single image instead, which replaces the live wallpaper.

## What happens when you press Get

For each checked sub-theme, in order:

1. Every enabled and usable source is searched, up to 3 pages each. Each page is one request counted against that source's limit. A source stops early when it has no more pages or when 50 matching images were found for the sub-theme.
2. Results from all sources are merged. Images already listed in `downloaded.txt`, and duplicates within the run, are dropped.
3. Each remaining image is downloaded to `<output folder>/<sub-theme>/<source>_<id>_<width>x<height>.jpg`, for example `wallhaven_abc123_1920x1080.jpg`. Characters that are not allowed in folder names (spaces and `< > : " / \ | ? *`, plus control characters) become `_`.
4. Each saved image ID is appended to `downloaded.txt`, so it is never downloaded again, even if you delete the file.

A short pause is added between pages and between downloads to stay polite with the services.

### How images are matched to your sizes

- The selected sizes are tried from the largest to the smallest. An image is assigned the first size that fits entirely inside it (both width and height at least as large).
- With the exact-size option, the image must match a selected size exactly.
- Orientation is requested from sources that support it when all selected sizes are landscape (width ≥ height) or all are portrait. With a mix of both, no orientation is requested.
- Pexels and Unsplash crop to the target size on their side. For every other source, Oxywall downloads the image, crops it from the center to the target ratio, resizes it with Lanczos3 and saves a JPEG at quality 95. An image that is already a JPEG of exactly the target size is saved untouched. An image smaller than the target is skipped and reported in the log.

### Limits, errors and stopping

- A request that fails with HTTP 429, 500, 502, 503, 504 or a network error is retried up to twice, waiting as long as the service asks (30 s at most).
- Rate-limited sources are listed under the **Get** button with a countdown.
- When a source reaches its request limit, the log tells you when it is available again and the run continues with the other sources. If every source is limited, the run ends.
- When a source answers with HTTP 400, 401, 403 or 429 (invalid key, quota exceeded…), it is disabled for the rest of the run. If no source is left, the run ends.
- Other download errors only skip the image concerned.
- **Stop** is checked between sub-themes and between images.

## Where things are saved

See [CONFIGURATION.md](CONFIGURATION.md#where-files-are-stored).
