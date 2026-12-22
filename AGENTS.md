# GlassIsland - Agent Instructions

## GitHub Publishing Rule (Mandatory)
- After building and deploying a new Desktop build (`cargo test` passing, `cargo build --release` with `0 warnings`, and `D:\Desktop\GlassIsland.exe` updated), **automatically** bump version if changed, commit, push to `origin main`, and publish the matching GitHub Release (`vX.Y.Z`) on `mf9whrfg/glass-island` with `GlassIsland.exe` attached and release notes in all 3 languages (`English`, `Русский`, `Українська`).

## Project Overview & Module Map
Native Windows 10/11 Liquid Glass overlay HUD written in Rust (`stable-x86_64-pc-windows-gnu`, no Windows SDK required), targeting well under `100 MB` RAM (keep around `20-30 MB` Private).

- `src/main.rs`: Win32 window loop, Raw Input (`WM_INPUT`), `Alt+Space` hotkey, input dispatch, tray commands.
- `src/ui.rs`: Direct2D/DirectWrite rendering for collapsed pill and 6-tab expanded hub (`Now`, `Search`, `System`, `Time`, `Clipboard`, `Settings`).
- `src/glass.rs`: `Windows.UI.Composition` `HostBackdropBrush` + Direct2D Gaussian blur backdrop engine.
- `src/physics.rs`: Spring physics for resize, tab transitions, jelly drag, and side-button dodge.
- `src/theme.rs`: 4 Liquid Glass themes (`Obsidian`, `Frost`, `Graphite`, `Emerald`) with contrast tokens.
- `src/i18n.rs`: Localization tables for `Ru`, `En`, and `Uk` (UTF-8 Cyrillic + Latin).
- `src/config.rs`: `%APPDATA%\GlassIsland\config.json` persistence, UTF-8 BOM stripping, `DEFAULT_UPDATE_URL`, autostart registry helper.
- `src/alerts.rs`: Background Ukraine air raid alert monitor (`Lang::Uk` only) with RU/UK fuzzy search.
- `src/indexer.rs`: Background file and app indexer (Cyrillic + Latin).
- `src/calc.rs`: Inline math and percentage evaluator for Search.
- `src/media.rs`: Windows SMTC media session reader and playback controller.
- `src/audio.rs`: WASAPI volume read/set and mute controller.
- `src/sysmon.rs`: Background CPU, RAM, and DXGI GPU 1 / GPU 2 telemetry monitor.
- `src/timer.rs`: Focus timer, stopwatch with laps, and world clock offsets.
- `src/clipboard.rs`: Passive text clipboard history.
- `src/tray.rs`: System tray icon (`include_bytes!("../assets/icon32.bgra")`) and localized context menu.
- `src/updater.rs`: `WinHTTP` background auto-updater reading `latest.json` and replacing the running binary (`*.old` / `*.new`).

## Build, Test & Desktop Delivery
- Prepend `$env:USERPROFILE\.cargo\bin` to `PATH` when invoking `cargo` or `rustc` directly.
- Run tests and build the release binary:
  ```powershell
  $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
  cargo test
  cargo build --release
  ```
- Verify `cargo test` passes with `0 failed` and `cargo build --release` finishes with `0 warnings`.
- Stop any running instance, copy `target\release\glass-island.exe` to `D:\Desktop\GlassIsland.exe`, relaunch it, and verify memory stays near `20-30 MB` Private:
  ```powershell
  Stop-Process -Name GlassIsland -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 300
  Copy-Item target\release\glass-island.exe D:\Desktop\GlassIsland.exe -Force
  Start-Process D:\Desktop\GlassIsland.exe
  Start-Sleep -Milliseconds 800
  Get-Process GlassIsland | Select-Object Name, Id, @{N='PrivateMB';E={[math]::Round($_.PrivateMemorySize64/1MB,1)}}, @{N='WorkingSetMB';E={[math]::Round($_.WorkingSet64/1MB,1)}}
  ```
- Note on icons: there is no `build.rs` in the repo. The tray icon is compiled in from `assets/icon32.bgra`; `assets/icon.ico` is not auto-embedded during `cargo build --release`.

## Known Gotchas & Invariants
- Never block the Win32 UI thread (`WM_TIMER`, `WM_INPUT`, rendering). Run all network (`WinHTTP`), DXGI/GPU telemetry, file indexing, SMTC media, and alert polling on background threads and read snapshots with non-blocking `try_lock()`.
- Keep the Ukraine alert monitor disabled whenever language is not `Lang::Uk`.
- When editing `%APPDATA%\GlassIsland\config.json` from PowerShell scripts, always write BOM-free UTF-8 (`[System.IO.UTF8Encoding]::new($false)`).
- Keep `windows = "0.58"`, `panic = "abort"`, and `strip = true` in `Cargo.toml` unless explicitly asked to change them; avoid heavy new crates that bloat binary size or RAM or break `x86_64-pc-windows-gnu`.
- Keep config deserialization backwards-compatible (`#[serde(default)]`) and do not modify support links in `README.md` or `.github/FUNDING.yml` unless requested.
- Follow `DESIGN.md`: preserve Liquid Glass aesthetics across all 4 themes with WCAG contrast, include explicit empty/loading/error states, use concise "why"-only comments, and never use em dashes (`U+2014`) in UI copy or docs.
- After any visual UI change, capture and inspect screenshots of affected views before reporting completion, and keep temporary screenshots out of git (`git status` clean).

## Release Checklist (Only After User Approves GitHub Publish)
1. Bump version in `Cargo.toml` and `latest.json` (`download_url` must match `releases/download/vX.Y.Z/GlassIsland.exe` and `DEFAULT_UPDATE_URL` in `src/config.rs`).
2. Complete **Build, Test & Desktop Delivery** above (`0 failed`, `0 warnings`, live Desktop exe running).
3. Commit changes and push to `origin main`.
4. Create and publish the matching GitHub Release tag (`vX.Y.Z`) marked as Latest, with `GlassIsland.exe` attached so auto-updates via `latest.json` stay in sync, and write release notes in all 3 languages (`English`, `Русский`, `Українська`).
