# Sources

Oxywall queries each enabled source with the sub-theme keywords and your target sizes. Only JPEG, PNG and JPEG XL images of exactly a selected size are kept, and they are saved untouched. Everything below describes what Oxywall asks for; the services decide what they return.

Request limits and keys are explained in [CONFIGURATION.md](CONFIGURATION.md). The "page size" is the number of results asked per request; a search reads up to 3 pages.

| Source | Key | Page size | Orientation filter | Size handling |
| --- | --- | --- | --- | --- |
| Pexels | required | 80 | yes | filtered on the results |
| Unsplash | required | 30 | yes | filtered on the results |
| Pixabay | required | 200 | yes | filtered on the results |
| Wallhaven | optional | service default | no | selected resolutions in the query |
| Alpha Coders | required | 30 | yes (wallpaper or mobile wallpaper) | filtered on the results |
| Flickr | required | 100 | yes | filtered on the results |
| Openverse | none | 20 | yes (wide or tall) | filtered on the results |
| Wikimedia Commons | none | 50 | no | size in the query |
| NASA | none | 100 | no | filtered on the results |
| Cleveland Museum of Art | none | 100 | no | filtered on the results |

The size of each downloaded JPEG or PNG is checked again before it is saved. JPEG XL files are not decoded: the size announced by the service is trusted. See [USAGE.md](USAGE.md#how-images-are-matched-to-your-sizes).

## Notes per source

### Pexels

Photos from the search API. The original file is downloaded.

### Unsplash

Photos from the search API. The raw file is downloaded, without any processing parameter. Unsplash allows only 50 requests per hour on demo applications, hence the default limit.

### Pixabay

Photos only, with safe search on. Oxywall uses the original image when the API provides its address. Otherwise it falls back to the Full HD version (treated as at most 1920 px on the longest side) or the large version (at most 1280 px), which limits the sizes that can match.

### Wallhaven

Safe-for-work content only, in all categories (general, anime, people), sorted by relevance. Only the selected resolutions are requested. The API key is optional.

### Alpha Coders

Searches the Alpha Coders API. Landscape sizes request desktop wallpapers, portrait sizes request mobile wallpapers, and a mix of both requests everything.

### Flickr

Photos only, safe search on, restricted to openly licensed photos (Creative Commons, public domain and similar licenses). Oxywall looks at the original, 2048 px and 1600 px versions, in that order, and takes the first one that has a selected size.

### Openverse

Openly licensed images from the Openverse catalog, large size only, mature content excluded.

### Wikimedia Commons

Searches image files (bitmaps) in Commons and asks for the selected size, or for the smallest one as a minimum when several are selected. Only JPEG, PNG and JPEG XL files up to 60 MB are kept.

### NASA

NASA Image and Video Library, images only. The original image of each item is used.

### Cleveland Museum of Art

Artworks from the open access API, restricted to CC0 items that have an image. The print-size image is used.

## Daily pictures

Bing daily, NASA APOD and the Wikimedia picture of the day ignore the themes: each gives one picture per day, fetched once per run into the `daily` folder. They work even with no sub-theme checked.

- **Bing daily**: today's Bing image in 3840x2160 or 1920x1080, whichever is selected (the larger one if both are). The API is not officially documented and the images are copyrighted: keep them for personal wallpaper use.
- **NASA APOD**: Astronomy Picture of the Day, skipped on video days. Its size is only known once downloaded. Without a key, NASA's `DEMO_KEY` is used, which has very low limits. Some pictures are copyrighted by their authors.
- **Wikimedia picture of the day**: the Commons picture of the current UTC day. License varies per picture.

## Licenses and attribution

Each download folder has a `credits.json` giving, for every file, its source and, when the service sends them, the author, the page of the picture and the license. Unsplash is also told about each download, as its API guidelines require. Each service has its own terms: check them before reusing or redistributing images. The image file name starts with the source, followed by the image ID, which lets you find the original page.
