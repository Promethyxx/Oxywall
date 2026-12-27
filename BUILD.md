# Building from source

## Android (arm64, Android 12+)
Requires the Android SDK, the NDK, the Kotlin compiler (with `KOTLIN_HOME` set to its folder) and a release keystore.

```powershell
rustup target add aarch64-linux-android
cargo install cargo-apk2 --locked
$env:CARGO_APK_OXYWALL_KEYSTORE = "C:\path\to\oxywall.jks"
$env:CARGO_APK_OXYWALL_KEYSTORE_PASSWORD = "password"
cargo apk2 build --profile oxywall --lib
```

The APK is written to `target/oxywall/apk/`. The CI uses the `ANDROID_KEYSTORE` (base64) and `ANDROID_STORE_PASSWORD` repository secrets.

## Linux x64, Windows x64
* cargo build

## Linux ARM64
* cargo build --target=aarch64-unknown-linux-gnu

## Fuzzing
Requires Rust nightly, on Linux.
* cargo install cargo-fuzz --locked
* cargo +nightly fuzz run api
* cargo +nightly fuzz run files
* cargo +nightly fuzz run images

On GitHub, run the `Oxywall Fuzz` workflow manually.
