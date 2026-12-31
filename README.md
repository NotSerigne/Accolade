<div align="center">
  <img src="src-tauri/icons/128x128.png" alt="Accolade Logo" width="96" />

  # Accolade

  **Give your achievements a second life.**

  [![Latest Release](https://img.shields.io/github/v/release/NotSerigne/Accolade?style=flat-square&color=c8a96e&label=version)](https://github.com/NotSerigne/Accolade/releases/latest)
  [![Downloads](https://img.shields.io/github/downloads/NotSerigne/Accolade/total?style=flat-square&color=c8a96e)](https://github.com/NotSerigne/Accolade/releases)
  [![License](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
  [![Tauri](https://img.shields.io/badge/Tauri-v2-FFC131?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
  [![Svelte](https://img.shields.io/badge/Svelte-5-FF3E00?style=flat-square&logo=svelte&logoColor=white)](https://svelte.dev/)
  [![Rust](https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

  _A Windows desktop app that tracks, enriches, and displays your achievements from emulated, cracked, and legitimate games — with real-time overlay notifications, live in-game HUD, playtime tracking, and a modern customizable UI._

  [Download](#-download) • [What's New in v1.6](#-whats-new-in-v16) • [Features](#-features) • [Supported Sources](#-supported-emulators--sources) • [Setup](#-setup) • [Contributing](#-contributing)

</div>

---

## ⬇️ Download

Head to the [**Releases**](https://github.com/NotSerigne/Accolade/releases/latest) page and grab the `.msi` installer or the `.exe` setup.

> **Requirements**: Windows 10 / 11 (64-bit). WebView2 is usually already installed; if not, Windows will prompt you automatically.

---

## 🚀 What's New in v1.6

- 🎨 **Complete Monochrome UI Redesign & Custom Window Chrome** — New unified minimalist design system (`tokens.css`), frameless custom window top bar, refined command palette (`Ctrl+K`), custom artwork modal, redesigned Home carousel, Library preview, Game page, and unified Progression hub (Overview, Activity, Journal, Objectives, Compare).
- ⚡ **Startup & Navigation Performance** — Sub-500ms startup and sub-100ms page navigation powered by layered data caching, split per-language locale modules (`en`, `fr`, `de`, `es`, `it`), memoized progression metrics, and optimized Rust backend paths.
- 🔔 **In-Game Overlay, HUD & Visual Polish** — Redesigned HUD tracker and achievement notifications, restored Steam avatar XP ring, cover progress & hover clipping fixes, rarity glow, fixed overlay positioning and accent color synchronization, refined console skins, and visible default scanned paths in Settings.
- ⬆️ **Redesigned Auto-Update Experience** — New auto-update notice, non-intrusive topbar reminder pill when dismissed, and an upgraded Settings update card.

<details>
<summary>Previous release highlights (v1.5, v1.4, v1.3 & v1.2)</summary>

### v1.5

#### 🏆 Platinum Hunter Tools
- 📝 **Personal Achievement Notes** — Add personal notes to any achievement, visible on the game page and directly inside the in-game HUD tracker.
- 🏷️ **Hunting Markers & Filters** — Tag achievements (`Missable`, `Multi`, `NG+`, `Buggy`) with remaining-missable counters and dedicated tag filters.
- ⏳ **Estimated Time Left to 100%** — Cross-references HowLongToBeat (Completionist) durations with your playtime in both the Library (with dedicated sorting) and Objectives page.

#### 🔔 In-Game Experience & Notifications
- 🎨 **5 Customizable Notification Skins** — Choose between **Accolade**, **PS5**, **Xbox 360**, **Steam Deck**, and **Retro 8-bit** overlay styles with an interactive live preview in Settings.
- 🔊 **Milestone & Platinum Alerts** — Dedicated notifications and configurable sounds for **25% / 50% / 75%** progress milestones and **100% Platinum** completion.

#### 📊 Showcase, Journal & Social
- 🖼️ **Profile Showcase (Trophy Cabinet)** — Pin up to 3 favorite 100% games and 3 rarest achievements on the Stats page, and export a profile showcase card as PNG.
- 📅 **Automatic Play Session Log** — Automatically logs gameplay sessions in the Journal alongside a 7-day weekly playtime chart.
- 🎲 **Backlog Roulette ("What to hunt tonight?")** — Spin the roulette on the Objectives page to pick a started game or a near-unlock achievement.
- 🤝 **Direct Steam Profile Comparison** — Compare libraries directly via SteamID64, Steam profile URL, or vanity ID (with recent friends history), alongside offline `.json` import.

### v1.4

- 🧩 **Steam Achievement Sets (Base Game & DLC Separation)** — Native support for Steam achievement groups (`IPlayerService/GetGameAchievements/v1` & binary `UserGameStatsSchema_*.bin` parsing), automatically separating **Base Game** achievements from **DLC / Expansion** sets.
- 🏆 **Dual Completion Gauges (% Platinum vs. % Total with DLC)** — Independent **Platinum Progress (Base Game)** and **Total Progress (with DLC)** bars across game pages, library cards, objectives, stats, and completion filters, so DLCs never revoke an earned Base Game Platinum.
- 🗂️ **Per-Set Filtering & Mini Progress Bars** — Interactive set selector tabs (`All Sets`, `Base Game`, and each DLC set with `DLC` badges) featuring individual unlock counts and mini progress bars on the game page.
- 🏛️ **Archived & Developer-Only Achievement Handling** — Automatically filters out private/developer-only groups and handles **archived** achievements accurately (excluded from required totals when locked, counted with an `Archived` badge when unlocked).
- 🖼️ **Library Hover Clipping Fixes** — Added grid padding and adjusted `content-visibility` containment on library game cards so hover elevation and glow effects render cleanly without clipping.
- ⚡ **Dependency Pruning & Faster Compile Times** — Removed unused Rust and frontend dependencies (`scraper`, `quick-xml`, `screenshots` replaced by native Win32 GDI fallback, unused Tailwind/SvelteKit plugins) and trimmed crate feature flags, streamlining the dependency tree for faster builds and a leaner binary.

### v1.3

- ✨ **Refined Glassmorphic UI & Full Light/Dark Themes** — Apple-inspired translucent surfaces (`backdrop-filter`), specular borders, crisp inline SVG icons, `Inter` / `SF Pro` typography with `tabular-nums`, and seamless Light & Dark theme support.
- 🧭 **Compact Sidebar Dock & Hover Profile Popover** — Streamlined 76px sidebar with squircle game icons, dedicated Library shortcut, and a compact user dock that reveals a floating glassmorphic profile & XP card on hover/focus without overlapping page content.
- 🔍 **Spotlight Search & Full Keyboard Navigation** — Enhanced `Ctrl+K` topbar search with keyboard arrow navigation (`↑` / `↓` / `Enter` / `Escape`), quick section pills in Settings, clickable library cards/rows, and accessible focus states across the app.
- 🎨 **Rust-Powered Dynamic Game Theme Extraction** — Selecting any game as your theme extracts its vibrant dominant banner color directly in Rust (bypassing CDN CORS limits) and applies a synchronized accent palette and ambient backdrop across all views.
- ⏳ **Accurate Live HowLongToBeat (HLTB) Sync** — Rebuilt HLTB integration combining dynamic endpoint discovery, live Next.js `__NEXT_DATA__` game page parsing, and web-search fallback for accurate **Main Story**, **Main + Sides**, and **100% Completionist** times.
- 📌 **Redesigned In-Game HUD Tracker (`Alt+O`)** — Sleek glassmorphic achievement tracker overlay with expanded `480×460` viewport sizing so up to 4 tracked achievements, rarity badges, and progress bars display cleanly without clipping.
- ⚡ **Performance & Startup Optimizations** — Faster dev startup and Vite/WebView2 connection (`127.0.0.1`, pre-bundled Tauri deps, route warmup), O(1) indexed game lookups, debounced search filtering, and shared HTTP client pooling in Rust.

### v1.2

- 🕹️ **Live Process & Running Game Detection** — Automatically detects which game you are currently playing (both legitimate Steam installs and emulated/cracked games via `steam_appid.txt` + `steam_api(64).dll`, `OnlineFix.ini`, `steam_emu.ini`, `ColdClientLoader.ini`, `cream_api.ini`, `SmartSteamEmu.ini`, `ALI213.ini`) and displays a live **"Now Playing"** card in the sidebar.
- ⏱️ **Automatic & Manual Playtime Tracker** — Tracks your playtime in real time while a game is running, merges it with Steam playtime, displays your most-played games on the Stats page, and includes an inline manual playtime editor (`Hours` / `Minutes`) per game.
- ⏳ **HowLongToBeat (HLTB) Integration** — Fetches **Main Story**, **Main + Extra**, and **Completionist** durations from HowLongToBeat (with local disk caching and a custom estimate fallback editor) and compares them against your actual playtime with a visual progress bar.
- 📌 **Pinned Achievements & In-Game HUD (`Alt+O`)** — Pin any locked achievement to follow it in the Journal or bring up a transparent, click-through in-game HUD (`Alt+O` global shortcut) showing your pinned targets and closest-to-completion achievements.
- 📈 **Achievement Progress Bars & Milestone Notifications** — Reads intermediate achievement progress (`74/100`) from Goldberg (JSON & binary `stats.bin` paired with `UserGameStatsSchema_*.bin`), TENOKE, ALI213, and SmartSteamEmu, and triggers milestone notifications at **25%, 50%, and 75%**.
- 🎨 **Overlay Skins & Custom Sounds** — Choose between **Accolade**, **Steam**, **PlayStation 5**, **Xbox**, and **Minimal** notification skins, customize scale & duration, or import your own `.mp3`, `.wav`, `.ogg`, and `.m4a` unlock sounds (with separate normal & rare/platinum audio).
- 🎬 **Instant Replay GIFs (`Alt+F10`) & Screenshot Lightbox** — Rolling background screen buffer that saves an animated GIF clip on unlock or via `Alt+F10`, plus a full-screen gallery lightbox with game/achievement metadata and search filters.
- ✏️ **Manual Achievement Editor (with Date & Time)** — Lock or unlock any achievement directly from its card and pick a custom unlock date & time; changes are persisted in Accolade and written back to your local emulator files (`JSON`, `INI`, `TXT`).
- 🏆 **Gamerscore (XP), Profile Level & Activity Heatmap** — Dynamic XP points based on Steam global rarity (up to **200 XP** for Mythic `< 0.1%` + **250 XP** Platinum bonus), profile level progression bar in the sidebar, and a 52-week GitHub-style unlock heatmap on the Stats page.
- 💾 **One-Click Full Backup & Restore (`.zip`)** — Export and restore your entire Accolade configuration, custom sounds, caches, and all local emulator achievement folders in a single `.zip` archive.
- ⚡ **Smart Steam & SteamGridDB Sync Engine** — Built-in sync mutex, rate-limited `appdetails` requests with exponential backoff on HTTP `403`/`429`, persistent disk caching (`steam_appdetails_cache.json`), and automatic **SteamGridDB Plan B** name resolution.

</details>

---

## ✨ Features

### 🔔 In-Game Overlay & HUD
- **Real-time unlock notifications** — Instant overlay popup the moment an achievement unlocks or crosses a progress milestone (**25% / 50% / 75%**), no Alt-Tab needed.
- **5 Visual Skins** — **Accolade**, **PS5**, **Xbox 360**, **Steam Deck**, and **Retro 8-bit**, with configurable screen position and live Settings preview.
- **Custom Audio** — Built-in sound presets (*PS4*, *PS5*, *PS5 Platinum*, *Steam*, *Steam Deck*, *Windows 8/10/11*, *Xbox*, *Xbox Rare*) plus custom `.mp3` / `.wav` / `.ogg` / `.m4a` import, with separate slots for normal unlocks, milestones, and **100% Platinum**.
- **In-Game Achievement Tracker HUD (`Alt+A`)** — Toggle an on-screen transparent tracker showing your pinned achievements, personal notes, and progress for the running game.

### 📊 Library, Stats & Progression
- **Rich Steam & SteamGridDB Metadata** — Pulls localized achievement names, descriptions, icons, global completion percentages, genres, and high-res icons from Steam and SteamGridDB (with automatic fallback if Steam rate-limits requests).
- **Steam Achievement Sets & Dual Completion** — Separates **Base Game** and **DLC** achievement groups with per-set filter tabs and mini progress bars, handles **archived** achievements, and tracks **Platinum %** (Base Game) independently from **Total %** (with DLC).
- **Platinum Hunter Tools** — Per-achievement personal notes, hunting markers (`Missable`, `Multi`, `NG+`, `Buggy`), Backlog Roulette, and estimated time left to 100% from playtime + HowLongToBeat.
- **Playtime & Session Journal** — Automatic background session timer, manual playtime override, 7-day session chart in the Journal, and HLTB completion bars (**Main Story**, **Main + Extra**, **100% Completionist**).
- **Profile Showcase & Analytics** — XP & Level system in the sidebar, 52-week activity heatmap, rarity breakdown (*Mythic*, *Legendary*, *Epic*, *Very Rare*, *Rare*, *Uncommon*, *Common*), Top 5 rarest achievements, and a customizable Trophy Cabinet exportable as PNG.
- **Journal & Pinned Goals** — Chronological timeline of unlocked achievements and play sessions, personal objectives, and a dedicated **Pinned Achievements** section with one-click unpinning.
- **Manual Achievement Manager** — Toggle any achievement's unlocked state and edit its exact unlock timestamp directly from the game page.

### 📸 Media & Sharing
- **Auto Screenshots & `F12` Hotkey** — Automatically captures the screen on unlock (or manually via `F12`), links each screenshot to its game and achievement in a full-screen lightbox gallery, and exports share cards.
- **Automatic Replay GIF** — Rolling 6-second background screen buffer that saves an animated `.gif` clip when an achievement pops (when enabled in Settings).
- **Friend Comparison (Steam & Offline JSON)** — Compare directly via SteamID64, profile URL, or vanity ID (with recent friends history), or drag & drop a friend's exported `.json` profile onto the **Compare** page.
- **Full `.zip` Backup & Restore** — Safeguard all your emulator save/achievement files and Accolade data in one click from Settings.

---

## 📸 Screenshots

<p align="center">
  <img src="docs/screenshots/unlock-demo.gif" width="600">
</p>

<table>
<tr>
<td><img src="docs/screenshots/dashboard.png" width="400"></td>
<td><img src="docs/screenshots/gamepage.png" width="400"></td>
</tr>
</table>

<details>
<summary>More screenshots</summary>
<img src="docs/screenshots/theme.png" width="400">
<img src="docs/screenshots/language.png" width="400">
<img src="docs/screenshots/screenshots.png" width="400">
</details>

---

## 🕹️ Supported Emulators & Sources

Accolade automatically scans default directories as well as any custom folders you add in Settings:

| Source / Emulator | Default Location / Format |
| :--- | :--- |
| **Steam** | Official Steam library, family-shared games & local `userdata` |
| **Goldberg / GSE** | `%APPDATA%\Goldberg SteamEmu Saves` or `%APPDATA%\GSE Saves` (`achievements.json` + binary `stats.bin`) |
| **CODEX** | `%PUBLIC%\Documents\Steam\CODEX` or `%APPDATA%\Steam\CODEX` (`achievements.ini`) |
| **RUNE** | `%PUBLIC%\Documents\Steam\RUNE` or `%APPDATA%\Steam\RUNE` (`achievements.ini`) |
| **OnlineFix** | `%PUBLIC%\Documents\OnlineFix` (`achievements.ini` / `Stats.ini`) |
| **Empress** | `%APPDATA%\Empress` or `%PUBLIC%\Documents\Empress` (`achievements.json`) |
| **TENOKE** | Game folder `SteamData\user_stats.ini` & `%APPDATA%\TENOKE` |
| **FLT (FairLight)** | `%APPDATA%\FLT` (`achievements.ini` / `achievements.txt`) |
| **SmartSteamEmu (SSE)** | `%APPDATA%\SmartSteamEmu` (`achievements.ini` / `stats.bin`) |
| **ALI213 / Valve** | `Profile\Stats\Achievements.Bin` / `.ini` & `%APPDATA%\ALI213` |
| **CreamAPI** | `%APPDATA%\CreamAPI` (`achievements.ini` / `achievements.json`) |
| **RetroAchievements** | Retro console achievements synced via your RetroAchievements username & Web API Key |

---

## ⚙️ Setup

On first launch, a setup wizard will guide you through the configuration. You can also update these anytime in **Settings**:

| Setting | Required | How to get it |
| :--- | :---: | :--- |
| **Steam ID** (64-bit) | ✅ | [steamid.io](https://steamid.io) or your Steam profile URL |
| **Steam API Key** | ✅ | [steamcommunity.com/dev/apikey](https://steamcommunity.com/dev/apikey) |
| **SteamGridDB API Key** | ⬜ | [steamgriddb.com/profile/preferences/api](https://www.steamgriddb.com/profile/preferences/api) — HD icons & automatic fallback game names |
| **RetroAchievements API Key** | ⬜ | [retroachievements.org/settings](https://retroachievements.org/settings) — optional retro console sync |

### ⌨️ Default Global Shortcuts
| Shortcut | Action |
| :--- | :--- |
| **`Alt + A`** | Show / Hide the In-Game Achievement Tracker HUD |
| **`F12`** | Capture a manual screenshot of the running game |

---

## 🛠️ Build from source

You'll need [Node.js 20+](https://nodejs.org/), [Rust](https://www.rust-lang.org/tools/install) and the [Tauri v2 prerequisites](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/NotSerigne/Accolade.git
cd Accolade
npm install

# Development (hot-reload)
npm run tauri dev

# Type-check & unit tests
npm run check
cargo test --manifest-path src-tauri/Cargo.toml --lib

# Release build (installer output in src-tauri/target/release/bundle/)
npm run tauri build
```

---

## 🤝 Contributing

Contributions are welcome! To report a bug or suggest a feature, open an [Issue](https://github.com/NotSerigne/Accolade/issues/new/choose) using the appropriate template.

To submit code:

1. Fork the project
2. Create a branch (`git checkout -b feature/my-feature`)
3. Commit your changes
4. Open a Pull Request

> 🇫🇷 The developer is French — feel free to open issues or discussions in French too.

---

## 📔 Legal

⚠️ The software offered here is solely for informational purposes and does not facilitate or promote unauthorized access to copyrighted content.

Use of the software given here is at your own risk. There is no explicit or implicit warranty; this is offered just as is.
The authors and firm disclaim all liability for any harm that may occur to you or your computer as a result of installing or using the free software and its accompanying documentation on this website.
And for anything that might happen as a result of using or not being able to use the resources on this website.

No cracking scene groups are connected to or involved with the software offered here.

Software provided here is not affiliated nor associated with Steam, © Valve Corporation, Uplay, © Ubisoft and data from their API is provided as is without any express or implied warranty.

The software offered here is not connected to Steam or copyright Valve Corporation, and information from their API is given without any kind of explicit or implicit guaranty.

Copyright and other trademarks belong to their respective owners. The use of third-party resources is not meant to violate any copyright or trademark. The materials of this project are protected by copyright, unless otherwise noted.

---

## 📄 License

Distributed under the [MIT License](LICENSE). © 2025–2026 NotSerigne.

---

<div align="center">
  <sub>Accolade is not affiliated with Valve, Steam, or any game publisher.</sub>
</div>
