# GlassIsland Design Direction (v0.2.0)

Design Read: Top-center Windows desktop utility HUD and instant launcher in Liquid Glass style, localized in Russian by default with jelly drag/dodge physics and persistent 6-tab navigation.
Dial: ENERGY 2 / RHYTHM 2 / MOTION 3

## Unified Navigation & Layout
- **Collapsed Pill**: `232 x 34` (hover `256 x 38`), shows active media equalizer or clock on the left, active timer/stopwatch or `CPU %` on the right.
- **Persistent 6-Tab Header** (`604px` expanded width): `Сейчас` | `Поиск` | `Система` | `Время` | `Буфер` | `Настройки` + close `×`. Opening Search via `Alt+Space` keeps all 6 tabs accessible at the top.
- **Jelly Drag & Dodge Physics**: `pos_x` / `pos_y` (`stiffness=220, damping=15.5`) and `jelly_w` / `jelly_h` (`stiffness=340, damping=13.5`) give tactile squash-and-stretch when dragging by the header or dodging away by `1x` width on mouse side buttons (`XBUTTON1`/`XBUTTON2`).

## 4 Curated Liquid Glass Themes (R-25, R-29, R-34)
1. **Обсидиан (Obsidian, default dark)**: Base `#0E1218` (52% live / 88% fallback), primary `#F4F7FB` (>11:1), secondary `#A8B6C8` (>5.8:1), accent `#5AC8FA` (Glacier Sky).
2. **Лёд (Frost, light crystal glass)**: Base `#EFF4FA` (76% live / 94% fallback), primary `#0E1726` (>11:1), secondary `#475569` (>6.2:1), accent `#0B63CE` (Deep Cobalt).
3. **Графит (Graphite, warm smoked slate)**: Base `#17161B` (58% live / 90% fallback), primary `#F7F5F2` (>11:1), secondary `#B9B4AE` (>5.8:1), accent `#F59E0B` (Warm Amber).
4. **Изумруд (Emerald, deep forest glass)**: Base `#0B1714` (56% live / 89% fallback), primary `#F1FAF7` (>11:1), secondary `#9AC2B6` (>6.0:1), accent `#34D399` (Mint Emerald).

## Typography & Radius Hierarchy
- `Segoe UI` via grayscale DirectWrite (`12.5px` tabs/pill, `16px` search input, `13.5px` rows, `11.5px` telemetry/paths, `32px` tabular timer/stopwatch).
- Radii: `17px` collapsed pill, `22px` expanded panel, `10px` tabs/rows, `8px` chips/buttons, `3px` progress/telemetry tracks.

## Copy & Hygiene Rules (R-02, R-16, R-27)
- Zero em dashes (`—`); use middle dot (`·`), colon (`:`), or comma.
- Explicit empty, loading, and error states for media, search, clipboard, DXGI GPU fallback, and auto-updater.
