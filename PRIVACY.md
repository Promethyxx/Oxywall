# Privacy Policy – Oxywall

Last updated: 2026-12-23

The developer of Oxywall (Promethyxx) does not collect, receive, sell or share any personal data. Oxywall has no account, no analytics, no telemetry, no advertising and no server operated by the developer.

Oxywall is a wallpaper downloader. It downloads images from the third-party image services you enable, using the API keys you provide when a service requires one.

## Data stored on your device

- **Settings**: your output folder, image sizes, language, enabled sources and request limits (`config.json`), your themes (`themes.json`) and your request counters (`usage.json`).
- **API keys**: stored in a `.env` file, unencrypted. On desktop, you choose where it is saved. On Android, it is kept in the app's private storage.
- **Download history**: a `downloaded.txt` file lists the IDs of the images already downloaded, so they are not downloaded twice. On desktop it is kept in your output folder, on Android in the app's private storage.
- **Wallpapers**: saved in your output folder (`wallpapers` next to the executable, or your Pictures folder; `Pictures/Oxywall` on Android).

On desktop, settings are stored in an `oxywall_config` folder next to the executable when that folder is writable, otherwise in your local application data folder (`oxywall`).

## Network connections

Oxywall connects to the network only to search and download wallpapers, and only to the sources you enable:

- **Pexels** (`api.pexels.com`): receives your search terms, the requested sizes and your Pexels API key. See https://www.pexels.com/privacy-policy/
- **Unsplash** (`api.unsplash.com`): receives your search terms, the requested sizes and your Unsplash API key. See https://unsplash.com/privacy
- **Pixabay** (`pixabay.com`): receives your search terms, the requested sizes and your Pixabay API key. See https://pixabay.com/service/privacy/
- **Wallhaven** (`wallhaven.cc`): receives your search terms, the requested sizes and your Wallhaven API key if you entered one. See https://wallhaven.cc
- **Wallpaper Abyss** (`api.alphacoders.com`): receives your search terms, the requested orientation and your Alpha Coders API key. See https://alphacoders.com
- **Flickr** (`api.flickr.com`): receives your search terms, the requested orientation and your Flickr API key. See https://www.flickr.com/help/privacy
- **Openverse** (`api.openverse.org`): receives your search terms and the requested orientation. No key. See https://wordpress.org/about/privacy/
- **Wikimedia Commons** (`commons.wikimedia.org`): receives your search terms and the requested sizes. No key. See https://foundation.wikimedia.org/wiki/Policy:Privacy_policy
- **NASA Image and Video Library** (`images-api.nasa.gov`): receives your search terms. No key. See https://www.nasa.gov/privacy/
- **Cleveland Museum of Art** (`openaccess-api.clevelandart.org`): receives your search terms. No key. See https://www.clevelandart.org/privacy-policy
- **Bing** (`www.bing.com`): a request for the daily image, no search terms, no key. See https://privacy.microsoft.com/privacystatement
- **NASA APOD** (`api.nasa.gov`): receives your NASA API key, or the public `DEMO_KEY`. See https://www.nasa.gov/privacy/
- **Wikimedia picture of the day** (`commons.wikimedia.org`): receives today's date. No key. See https://foundation.wikimedia.org/wiki/Policy:Privacy_policy

Every request carries a `User-Agent` header naming Oxywall, its version and this repository, as some of these services require.

Images are then downloaded from the addresses these services return.

Like any website, these services also see your IP address.

## Permissions

- **Internet** (Android): used to contact the services above.
- **Set wallpaper** (Android): used to apply a picture you choose, or to run the live wallpaper.

On Android, the app only reads the folder or the image you pick in the system picker.

## Deleting your data

Delete the `oxywall_config` folder (or the `oxywall` folder in your local application data), your `.env` file, and your wallpapers folder. On Android, uninstall the app.

## Contact

Questions: https://github.com/Promethyxx/Oxywall/issues
