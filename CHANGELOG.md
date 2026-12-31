## [2.1.1] - 2026-12-31

### 🐛 Bug Fixes

- *(fuzz)* Point the targets at the sources module

### 🚜 Refactor

- *(download)* Report typed events instead of text
- *(download)* Split the module by responsibility
- *(sources)* Give each source its own file
- *(platform)* Group the code specific to each system
- *(ui)* Split the state of the app

## [2.1.0] - 2026-12-27

### 🚀 Features

- *(keys)* Store API keys in the system keyring
- *(credits)* Save the author and license of each picture
- *(rotation)* Log the errors of scheduled runs

### 🐛 Bug Fixes

- *(rotation)* Keep rotating when a picture cannot be read
- *(env)* Keep unrelated lines when saving the .env file
- *(windows)* Schedule the Store version through its execution alias
- *(flatpak)* Hide wallpaper and rotation controls that cannot work
- *(rotation)* Untick the rotation when scheduling it fails
- *(config)* Report and keep an unreadable config.json
- *(download)* Do not stop the whole run on a folder or log error
- *(download)* Do not fetch again images of the wrong size
- *(linux)* Detect screens rotated to portrait
- *(sources)* Keep a source enabled after a bad request
- *(ui)* Remember the chosen theme
- *(android)* Keep API keys out of cloud backups
- *(windows)* Run PowerShell from its system folder
- *(sources)* Sanitize identifiers received from the APIs
- *(download)* Require HTTPS and limit the size of responses
- *(flatpak)* Narrow the sandbox permissions
- *(ui)* Limit the log kept in memory
- *(storage)* Write pictures and settings in one step

### 📚 Documentation

- *(privacy)* Describe what is really sent and stored

### 🚜 Refactor

- Remove unwrap and expect outside tests

### 🧪 Testing

- *(fuzz)* Cover picture inspection and .env files, and keep the corpus

### ⚙️ Miscellaneous Tasks

- Merge Android build into CI/CD workflow
- Merge coverage and Scorecard workflows
- Run fuzz, coverage and Scorecard weekly
- Delete previous runs after success in every workflow
- Pass the Android keystore and password without writing them in the checkout
- Decode the Android keystore only after installing the tools
- Publish checksums and provenance, and never overwrite a release
- Lint and test on Windows and macOS
- Replace deprecated launchctl, AppStream and Actions settings
## [2.0.0] - 2026-12-24

### 🚀 Features

- [**breaking**] Download only pictures of a selected size and save them untouched
## [1.8.0] - 2026-12-23

### 🚀 Features

- *(android)* Set the wallpaper and rotate it with a live wallpaper
## [1.7.0] - 2026-12-23

### 🚀 Features

- Rotate the wallpaper from any folder through the system scheduler
## [1.6.0] - 2026-12-23

### 🚀 Features

- Detect screen resolutions and tick them
## [1.5.0] - 2026-12-23

### 🚀 Features

- Set images as desktop wallpaper, one per screen
## [1.4.0] - 2026-12-23

### 🚀 Features

- Add Bing daily, NASA APOD and Wikimedia picture of the day
## [1.3.0] - 2026-12-23

### 🚀 Features

- Retry transient errors and show rate-limited sources

### 📚 Documentation

- Add roadmap link to README
- *(roadmap)* Drop custom themes, already available
## [1.2.2] - 2026-12-21

### 🐛 Bug Fixes

- *(sources)* Avoid underflow on a zero custom size

### 📚 Documentation

- Update README badges, languages and screenshots
- Require tests for new functionality
- Add OpenSSF Best Practices badge

### 🧪 Testing

- Add on-demand fuzz targets for API responses and local files
- Cover interface clicks, downloads and source parsers

### ⚙️ Miscellaneous Tasks

- Add manual OpenSSF Scorecard workflow and badge
- Pin actions by SHA and limit write permissions
- Update deps
- Add test coverage and badge
## [1.2.1] - 2026-12-20

### 🚀 Features

- *(ui)* Show English name before native name in language list
- *(dev)* Add screenshots feature to capture every language

### 🐛 Bug Fixes

- *(ui)* Set window app_id to match desktop entry on Wayland
- *(i18n)* Translate download tab in German, Italian and Portuguese

### 📚 Documentation

- Update README roadmap
- Extract roadmap from README and add ROADMAP.MD
- Update ROADMAP
- Update ROADMAP
- Update ROADMAP
- Add usage guide
- Add configuration guide
- Add sources reference
- *(readme)* Link the new docs and fix feature descriptions
- *(build)* Fix minimum Android version
- *(readme)* Rename and replace screenshots
- Update README assets

### ⚙️ Miscellaneous Tasks

- Update Cargo.lock

### 💼 Other

- Raise the minimum Rust version to 1.100
## [1.2.0] - 2026-12-15

### 🚀 Features

- 6 new languages and automatic language detection
- *(android)* Save wallpapers without the all files access permission

### 🐛 Bug Fixes

- *(lang)* Use native names for new languages

### 📚 Documentation

- *(readme)* Update language roadmap
- *(readme)* Add macOS to supported platforms
- Rename LICENSE.MD to LICENSE
- *(contributing)* Restore Markdown formatting

### 🚜 Refactor

- Split lib.rs into config, themes, download and ui modules

### 🧪 Testing

- Cover rate limiting, themes, sizes and download helpers

### ⚙️ Miscellaneous Tasks

- Bump version to 1.1.0
- Run checks on pull requests
- *(msix)* Document why Nigerian Pidgin is not listed
- *(github)* Add bug report and feature request issue templates
- *(build)* Remove stray src/build.rs and translate build.rs comments to English
## [1.0.5] - 2026-12-15

### 🚀 Features

- *(ui)* Add select-all checkbox above themes list

### 🐛 Bug Fixes

- Allow font and certificate data licenses for cargo-deny

### 📚 Documentation

- Update README
- *(readme)* Point checks badge to oxywall_check workflow

### ⚙️ Miscellaneous Tasks

- Run fmt, clippy, tests and cargo-deny on push and PRs
- Split workflows into check, release, flatpak, dmg and android
- Publish to the Microsoft Store after release
- Read Microsoft Store product ID from repo variable
- Run checks only from the release workflow or manually
- Bump version to 1.0.5
## [1.0.3] - 2026-12-11

### 🚀 Features

- Add 7 image sources and 12 UI languages

### 📚 Documentation

- Add BUILD.md and PRIVACY.md, align README with other projects
- Update README
- Update README
- Add screenshot, features and badges to README

### ⚙️ Miscellaneous Tasks

- Translate build.rs comments to English

### 💼 Other

- Add oxyshop cargo profile for local release signing and anndroid sdk version 28 >31
## [1.0.0] - 2026-12-08

### 📚 Documentation

- Update changelog

### ⚙️ Miscellaneous Tasks

- Update flatpak
- Update deps
- Build Android APK and MSIX package
## [0.3.5] - 2026-12-06

### 🚀 Features

- Add lang fr

### 📚 Documentation

- Changelog

### ⚙️ Miscellaneous Tasks

- Update dep eframe to 0.38
- Prepare for 0.3.5
- Update

### 💼 Other

- Update deps and remove dotenvy
- Unsplash_API_Key
- Deletion deps lazy_static and rand
## [0.3.3] - 2026-11-29

### 📚 Documentation

- Update README roadmap
- Rename CONTRIBUTING
- Update README roadmap
- Add SECURITY.md
- Update README roadmap
- Update README roadmap
- Update README roadmap

### ⚙️ Miscellaneous Tasks

- Replace winres with winresource
- Add git-cliff config
- Add deny.toml
- Update title in window
- Release 0.3.3
- Replace logo with transparent round version
## [0.1.1] - 2026-05-24
