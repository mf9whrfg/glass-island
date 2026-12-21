# GlassIsland - Agent Instructions

## GitHub Publishing Rule (Mandatory)
- **Never** run `git push` or create/publish a GitHub Release automatically after making changes.
- After **every** change (code, docs, assets, or config), explicitly ask the user whether to publish/push the changes to GitHub (`mf9whrfg/glass-island`) and whether to create a new release tag (`vX.Y.Z`).
- Wait for explicit confirmation before committing to remote, pushing, or uploading a release.

## Project Overview & Module Map
Native Windows 10/11 Liquid Glass overlay HUD written in Rust (`stable-x86_64-pc-windows-gnu`, no Windows SDK required), targeting well under `100 MB` RAM (keep around `20-30 MB` Private).

- `src/main.rs`: Win32 window loop, Raw Input (`WM_INPUT`), hotkeys (`Alt+Space`), keyboard/mouse dispatch, tray commands.
- `src/ui.rs`: Direct2D/DirectWrite rendering for collapsed pill and 6-tab expanded hub (`Now`, `Search`, `System`, `Time`, `Clipboard`, `Settings`).
- `src/glass.rs`: `Windows.UI.Composition` `HostBackdropBrush` + Direct2D Gaussian blur backdrop engine.
- `src/physics.rs`: Spring physics for resize, tab transitions, jelly drag, and side-button dodge.
- `src/theme.rs`: 4 Liquid Glass themes (`Obsidian`, `Frost`, `Graphite`, `Emerald`) with contrast tokens.
- `src/i18n.rs`: Localization tables for `Ru`, `En`, and `Uk`.
- `src/config.rs`: `%APPDATA%\GlassIsland\config.json` persistence, UTF-8 BOM stripping, default update URL fallback, autostart registry helper.
- `src/alerts.rs`: Background Ukraine air raid alert monitor (`https://vadimklimenko.com/map/statuses.json`, active only when `Lang::Uk`) with 153 oblasts/raions and RU/UK fuzzy search.
- `src/indexer.rs`: Background file and app indexer (up to 50,000 entries, Cyrillic + Latin).
- `src/calc.rs`: Inline math and percentage evaluator for Search.
- `src/media.rs`: Windows SMTC media session reader and playback controller.
- `src/audio.rs`: WASAPI volume read/set and mute controller.
- `src/sysmon.rs`: Background CPU, RAM, and DXGI GPU 1 / GPU 2 telemetry monitor.
- `src/timer.rs`: Focus timer, stopwatch with laps, and world clock offsets.
- `src/clipboard.rs`: Passive text clipboard history (up to 25 items).
- `src/tray.rs`: System tray icon and localized context menu.
- `src/updater.rs`: `WinHTTP` background auto-updater reading `latest.json` and replacing the running binary.

## Build, Test & Desktop Delivery
- Prepend `$env:USERPROFILE\.cargo\bin` to `PATH` when invoking `cargo` or `rustc` directly.
- Run tests and build the release binary:
  ```powershell
  cargo test
  cargo build --release
  ```
- Embed `assets/icon.ico` if needed, copy `target\release\glass-island.exe` to `C:\Users\user\Desktop\GlassIsland.exe`, stop any running instance before replacing, and relaunch `C:\Users\user\Desktop\GlassIsland.exe`.
- Verify `cargo test` passes with `0 failed` and `cargo build --release` finishes with `0 warnings`.
- Keep `C:\Users\user\Desktop\GlassIsland.exe` running live after completing changes.
- When editing `%APPDATA%\GlassIsland\config.json` from PowerShell scripts, always write BOM-free UTF-8 (`[System.IO.UTF8Encoding]::new($false)`).

## Performance & UI Standards
- Never block the Win32 UI thread (`WM_TIMER`, `WM_INPUT`, rendering). Run all network (`WinHTTP`), DXGI/GPU telemetry, file indexing, SMTC media, and alert polling on background threads and read snapshots with non-blocking `try_lock()`.
- Keep the Ukraine alert monitor disabled whenever language is not `Lang::Uk`.
- Follow `DESIGN.md` and `antislop` rules: preserve Liquid Glass aesthetics across all 4 themes with WCAG contrast, use concise "why"-only comments, and never use em dashes (`U+2014`) in UI copy or docs.
- After any visual UI change, capture screenshots of the affected views and inspect them before reporting completion.

## Release Checklist (Only After User Approves GitHub Publish)
1. Bump version in `Cargo.toml`, `latest.json`, and `README.md`.
2. Run `cargo test` and `cargo build --release`, embed `assets/icon.ico` if needed, copy `target\release\glass-island.exe` to `C:\Users\user\Desktop\GlassIsland.exe`, and verify the live Desktop exe (0 failed tests, 0 warnings).
3. Commit changes and push to `origin main`.
4. Create and publish the matching GitHub Release tag (`vX.Y.Z`) marked as Latest, with `GlassIsland.exe` attached so auto-updates via `latest.json` stay in sync.
