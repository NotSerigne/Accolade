# Changelog

All notable changes to Accolade are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

## [1.6.0] - 2026-12-31

### Added
- **Custom frameless window chrome**: dedicated top bar with native window controls (minimize, maximize/restore, close, drag region).
- **Unified Progression hub**: consolidated Overview, Activity, Journal, Objectives, and Compare tabs into a cohesive Progression view.
- **Custom artwork modal** (`ArtworkModal`): manage custom game artwork directly from the app.
- **Update reminder pill**: non-intrusive topbar pill shown when an update notice is dismissed.
- **Default scanned paths in Settings**: displays automatically scanned emulator folders with detection badges.

### Changed
- **Complete monochrome UI redesign**: unified minimalist design system (`tokens.css`) across Home, Library, Game page, Settings, Setup, Screenshots, HUD tracker, achievement notifications, and the auto-update notice/card.
- **Visual & UX polish**: refined console notification skins, Home carousel, animations, dynamic accent color calibration, cover progress indicators, and rarity glow effects.

### Performance
- **Startup & navigation optimizations**: reduced startup time (<500ms) and page navigation latency (<100ms) via layered frontend data caching (`dataCache`), split per-language locale modules (`en`, `fr`, `de`, `es`, `it`), and memoized progression metrics.
- **Rust backend optimizations**: streamlined commands, file watcher, HowLongToBeat sync, screenshots, replay buffer, and Discord RPC paths.

### Fixed
- **Steam avatar XP ring**: restored XP progression ring rendering on the Steam avatar.
- **Cover art clipping**: resolved clipping issues on game covers across views.
- **Overlay positioning & accent sync**: fixed overlay window positioning and synchronized accent colors across windows.
- **Duplicate search path detection**: prevents re-adding folders already covered by default scanned paths.

## [1.1.1] - Unreleased

### Fixed
- **Objectives**: clicking a game card now opens its game page, with keyboard
  activation supported as well.
- **Screenshot shortcut**: conflicting global shortcuts now show a clear error
  and restore the previously working shortcut.
- **Fullscreen overlay**: achievement notifications no longer trigger freeze or
  flicker in exclusive fullscreen games.
- **Steam metadata sync**: rate-limited or partial Steam responses now use
  cached metadata and achievements instead of leaving games unnamed or empty.
- **Background updates**: failed silent update checks no longer interrupt users
  with an error notification; explicit checks still report failures.

## [1.1.0] - Unreleased

### Added
- **Auto-update**: Accolade now checks GitHub Releases for new versions on
  startup and lets users download and install updates in-app, without
  reinstalling manually. A notification appears when an update is available,
  and a "Check for updates" button was added to Settings. Updates are
  cryptographically signed and verified before installation.

## [1.0.4] - 2025-08-07

### Fixed
- **Auto-start**: the main window no longer hides itself on a normal launch.
  `startMinimized` now only takes effect when the app is started by Windows
  auto-start (i.e. with the `--minimized` flag).
- **Goldberg notifications**: achievements were detected in the UI but no
  overlay notification was shown. The watcher now snapshots the previously
  unlocked set *before* merging live data, so newly unlocked achievements are
  correctly diffed against the pre-merge baseline.

## [1.0.3] - 2025-08-05

### Added
- Screenshots feature with configurable global shortcut.
- Auto-group games by emulator.
- PDF export of achievement profile.
- SteamGridDB icon support.
- Dynamic theme color extracted from game artwork.

### Fixed
- Various stability fixes and UI improvements.

## [1.0.0] - 2025-07-01

### Added
- Initial release.
- Achievement tracking for Goldberg, Empress, CODEX, OnlineFix, RUNE.
- Real-time overlay notifications.
- Steam metadata enrichment (names, icons, descriptions, rarity).
- Multi-language support: FR, EN, ES, DE, IT.
- Light / Dark / System theme with custom accent color.
- Auto-start with system.
- Minimize to tray.
