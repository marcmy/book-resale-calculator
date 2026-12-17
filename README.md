# Book Resale Calculator

A lightweight standalone calculator for quick book resale math. The Windows desktop application is now written in native Rust with Win32 controls and WinHTTP: no Electron, Node.js, WebView2, installer, or additional runtime is required.

Download the portable Windows EXE from [Releases](https://github.com/marcmy/book-resale-calculator/releases), place it wherever you prefer, and run it. The static browser version is still available: open `index.html` in your browser.

## Features

- Asking price, referral fee, variable closing fee, shipping materials, and billable weight.
- USPS Media Mail or custom shipping, with live fee, profit, and ROI calculations.
- Optional buy cost, target ROI, maximum buy price, and clipboard summary.
- Auto (Windows app theme), light, and dark themes; reset to defaults.
- Built-in USPS rates for offline use, cached updates, and background rate refresh.

## Rate updates

The bundled USPS Media Mail retail rates come from `rates.json` and the browser version uses the matching `rates.js`. The scheduled GitHub Actions updater checks official USPS Notice 123 daily (future-effective rates are not published early). The native app checks the repository's public rate feed in the background, at most once every 24 hours after a successful check, retrying hourly if offline. It validates the date, source and all 70 prices, rejects older/invalid rates, and uses the last valid cache or bundled data offline. A rate update does not require an app update.

Native settings and the rate cache live under `%APPDATA%\Book Resale Calculator Native`. The previous Electron cache is read when available; the old profile is not modified. Choose your theme once in the native app (Electron's Chromium localStorage theme is not imported). The optional `BRC_USER_DATA_DIR` environment variable points to an isolated directory for testing.

The desktop app never asks for seller credentials or calls marketplace APIs; its sole network request is the public rate feed.

## Build and test

On Windows 10/11 x64, install the stable Rust MSVC toolchain (minimum Rust 1.88) and Visual Studio Build Tools with the Windows SDK. Then run:

```powershell
cargo test --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

The x64 MSVC build statically links its C runtime. The executable is `target/release/book-resale-calculator.exe`. To test the portable window and its live controls without modifying user data:

```powershell
$env:BRC_SMOKE_TEST = '1'
Start-Process .\target\release\book-resale-calculator.exe -Wait
Remove-Item Env:BRC_SMOKE_TEST
```

Node.js is needed only to maintain/check the static browser version and scheduled rate scraper, never by the Windows app.

```powershell
node scripts/check-calculator.js
cargo test --locked --test browser_parity -- --ignored
node scripts/update-usps-media-mail-rates.js
```

See [native benchmarks](docs/native-benchmarks.md) for the initial measurements and [the Rust migration checklist](docs/rust-migration-audit.md) for release and security verification.
