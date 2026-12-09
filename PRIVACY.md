# Privacy Policy – Oxywall

Last updated: 2026-12-09

The developer of Oxywall (Promethyxx) does not collect, receive, sell or share any personal data. Oxywall has no account, no analytics, no telemetry, no advertising and no server operated by the developer.

Oxywall is a wallpaper downloader. It downloads images from third-party wallpaper services using the API keys you provide.

## Data stored on your device

- **Settings**: your output folder, image sizes, language and request limits (`config.json`), your themes (`themes.json`) and your request counters (`usage.json`).
- **API keys**: stored in a `.env` file, unencrypted. On desktop, you choose where it is saved. On Android, it is kept in the app's private storage.
- **Download history**: a `downloaded.txt` file in your output folder lists the IDs of the images already downloaded, so they are not downloaded twice.
- **Wallpapers**: saved in your output folder (`wallpapers` next to the executable, or your Pictures folder; `Pictures/Oxywall` on Android).

On desktop, settings are stored in an `oxywall_config` folder next to the executable when that folder is writable, otherwise in your local application data folder (`oxywall`).

## Network connections

Oxywall connects to the network only to search and download wallpapers:

- **Pexels** (`api.pexels.com`): receives your search terms, the requested sizes and your Pexels API key. See https://www.pexels.com/privacy-policy/
- **Unsplash** (`api.unsplash.com`): receives your search terms, the requested sizes and your Unsplash API key. See https://unsplash.com/privacy
- **Pixabay** (`pixabay.com`): receives your search terms, the requested sizes and your Pixabay API key. See https://pixabay.com/service/privacy/

Images are then downloaded from the addresses these services return.

Like any website, these services also see your IP address.

## Permissions

- **Internet** (Android): used to contact the services above.
- **All files access** (Android): used only to save wallpapers in `Pictures/Oxywall`.

## Deleting your data

Delete the `oxywall_config` folder (or the `oxywall` folder in your local application data), your `.env` file, and your wallpapers folder. On Android, uninstall the app.

## Contact

Questions: https://github.com/Promethyxx/Oxywall/issues
