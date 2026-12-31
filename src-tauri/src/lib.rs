// src-tauri/src/lib.rs
use crate::achievements::models::{Achievement, AchievementGroup, Game, SourceType};
use crate::achievements::steam::{
    fetch_player_achievements, fetch_steam_metadata_with_client, is_valid_game_name,
    normalize_steam_icon_url,
};
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};
use tauri_plugin_autostart::MacosLauncher;

const ACHIEVEMENT_SCHEMA_CACHE_VERSION: u32 = 2;

static APPDETAILS_IO_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static APPDETAILS_CACHE: OnceLock<Mutex<Option<(PathBuf, HashMap<u32, CachedAppDetails>)>>> =
    OnceLock::new();
static GAMES_CACHE_IO_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static GAMES_CACHE_SAVE_GEN: AtomicU64 = AtomicU64::new(0);

fn appdetails_io_lock() -> MutexGuard<'static, ()> {
    APPDETAILS_IO_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn appdetails_mem_cache() -> &'static Mutex<Option<(PathBuf, HashMap<u32, CachedAppDetails>)>> {
    APPDETAILS_CACHE.get_or_init(|| Mutex::new(None))
}

fn games_cache_io_lock() -> MutexGuard<'static, ()> {
    GAMES_CACHE_IO_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn write_file_atomic(path: &Path, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cache.json");
    let tmp_path = path.with_file_name(format!("{}.tmp.{}", file_name, std::process::id()));
    if let Err(err) = std::fs::write(&tmp_path, content) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.to_string());
    }
    if let Err(err) = std::fs::rename(&tmp_path, path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.to_string());
    }
    Ok(())
}

pub(crate) fn invalidate_appdetails_cache() {
    let _io = appdetails_io_lock();
    *appdetails_mem_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
}

pub(crate) fn games_cache_path(app_handle: &tauri::AppHandle) -> PathBuf {
    let mut path = app_handle
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    path.push("games_cache.json");
    path
}

pub(crate) fn load_games_cache(path: &Path) -> Vec<Game> {
    let Ok(bytes) = std::fs::read(path) else {
        return Vec::new();
    };
    serde_json::from_slice::<Vec<Game>>(&bytes).unwrap_or_default()
}

pub(crate) fn save_games_cache(path: &Path, games: &[Game]) {
    if let Ok(json) = serde_json::to_vec(games) {
        if let Err(err) = write_file_atomic(path, &json) {
            log::warn!("[games-cache] Failed to write {}: {}", path.display(), err);
        }
    }
}

pub(crate) fn save_games_cache_async(app_handle: &tauri::AppHandle, games: Vec<Game>) {
    let gen = GAMES_CACHE_SAVE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let path = games_cache_path(app_handle);
    std::thread::spawn(move || {
        let _io = games_cache_io_lock();
        if gen < GAMES_CACHE_SAVE_GEN.load(Ordering::SeqCst) {
            return;
        }
        save_games_cache(&path, &games);
    });
}

pub(crate) fn invalidate_games_cache(app_handle: &tauri::AppHandle) {
    GAMES_CACHE_SAVE_GEN.fetch_add(1, Ordering::SeqCst);
    let _io = games_cache_io_lock();
    let path = games_cache_path(app_handle);
    let _ = std::fs::remove_file(&path);
}

/// Last known-good Steam store metadata for a given AppID, persisted to disk.
#[derive(Serialize, Deserialize, Clone, Default)]
pub(crate) struct CachedAppDetails {
    pub name: String,
    pub header_image_url: String,
    pub background_image_url: String,
    pub game_icon_url: String,
    pub genres: Vec<String>,
    #[serde(default)]
    pub achievements: Vec<Achievement>,
    #[serde(default)]
    pub achievement_groups: Vec<AchievementGroup>,
    #[serde(default)]
    pub schema_version: u32,
    pub fetched_at: u64,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub custom_icon_copied: bool,
    #[serde(default)]
    pub steamgrid_icon_url: String,
}

pub(crate) fn appdetails_cache_path(app_handle: &tauri::AppHandle) -> PathBuf {
    let mut path = app_handle
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    path.push("steam_appdetails_cache.json");
    path
}

fn save_appdetails_cache_unlocked(path: &Path, cache: &HashMap<u32, CachedAppDetails>) {
    if let Ok(json) = serde_json::to_vec(cache) {
        if let Err(err) = write_file_atomic(path, &json) {
            log::warn!(
                "[appdetails-cache] Failed to write {}: {}",
                path.display(),
                err
            );
        }
    }
}

pub(crate) fn load_appdetails_cache(path: &Path) -> HashMap<u32, CachedAppDetails> {
    let _io = appdetails_io_lock();
    {
        let guard = appdetails_mem_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some((cached_path, data)) = guard.as_ref() {
            if cached_path == path {
                return data.clone();
            }
        }
    }

    let mut map: HashMap<u32, CachedAppDetails> = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let mut healed = false;
    // Heal any previously poisoned fallback names ("AppID 12345") in the disk cache
    // and migrate legacy Steam CDN achievement icon URLs to the current community_assets CDN.
    for entry in map.values_mut() {
        if !is_valid_game_name(&entry.name) && !entry.name.is_empty() {
            entry.name.clear();
            healed = true;
        }
        for ach in &mut entry.achievements {
            let new_icon = normalize_steam_icon_url(&ach.icon);
            if new_icon != ach.icon {
                ach.icon = new_icon;
                healed = true;
            }
            let new_gray = normalize_steam_icon_url(&ach.icon_gray);
            if new_gray != ach.icon_gray {
                ach.icon_gray = new_gray;
                healed = true;
            }
        }
    }
    if healed {
        save_appdetails_cache_unlocked(path, &map);
    }
    *appdetails_mem_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some((path.to_path_buf(), map.clone()));
    map
}

pub(crate) fn save_appdetails_cache(path: &Path, cache: &HashMap<u32, CachedAppDetails>) {
    let _io = appdetails_io_lock();
    *appdetails_mem_cache()
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some((path.to_path_buf(), cache.clone()));
    save_appdetails_cache_unlocked(path, cache);
}

/// Reads the disk cache to find a valid game name for `steam_id`.
pub(crate) fn lookup_cached_game_name(
    app_handle: &tauri::AppHandle,
    steam_id: u32,
) -> Option<String> {
    let cache = load_appdetails_cache(&appdetails_cache_path(app_handle));
    cache
        .get(&steam_id)
        .map(|c| c.name.trim().to_string())
        .filter(|n| is_valid_game_name(n))
}

/// Saves a newly resolved game name into the on-disk `steam_appdetails_cache.json`
/// without overwriting any existing valid name or metadata.
pub(crate) fn cache_resolved_game_name(app_handle: &tauri::AppHandle, steam_id: u32, name: &str) {
    if !is_valid_game_name(name) {
        return;
    }
    let path = appdetails_cache_path(app_handle);
    let mut cache = load_appdetails_cache(&path);
    let entry = cache.entry(steam_id).or_default();
    if !is_valid_game_name(&entry.name) {
        entry.name = name.trim().to_string();
        entry.fetched_at = now_unix();
        save_appdetails_cache(&path, &cache);
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct AppState {
    pub(crate) games: Mutex<Vec<Game>>,
    pub(crate) games_cache_loaded: (Mutex<bool>, Condvar),
    pub(crate) steam_api_key: Mutex<String>,
    pub(crate) sgdb_api_key: Mutex<String>,
    pub(crate) ra_username: Mutex<String>,
    pub(crate) ra_api_key: Mutex<String>,
    pub(crate) language: Mutex<String>,
    pub(crate) running_game: Mutex<Option<game_detector::RunningGame>>,
    pub(crate) screenshot_shortcut: Mutex<String>,
    pub(crate) hud_shortcut: Mutex<String>,
    pub(crate) is_syncing: AtomicBool,
}

/// Returns `true` when the game's achievement schema/icons need to be refreshed from Steam:
/// - New achievements were added to the game in `live_achievements` that aren't in `stored_schema`, or
/// - Any achievement in `stored_schema` is missing its icon URL.
pub(crate) fn needs_achievement_schema_refresh(
    stored_schema: &[Achievement],
    live_achievements: &[Achievement],
) -> bool {
    if stored_schema.is_empty() && !live_achievements.is_empty() {
        return true;
    }
    let schema_icons_by_key: HashMap<String, bool> = stored_schema
        .iter()
        .map(|a| (a.key.trim().to_lowercase(), !a.icon.trim().is_empty()))
        .collect();

    if schema_icons_by_key.values().any(|&has_icon| !has_icon) {
        return true;
    }

    for live in live_achievements {
        let key = live.key.trim().to_lowercase();
        if !key.is_empty() && !schema_icons_by_key.contains_key(&key) {
            return true;
        }
    }

    false
}

/// Fetches the latest achievement schema (localized names, descriptions, icon URLs, and groups)
/// from Steam for a single `steam_id`, updates `steam_appdetails_cache.json`, and returns
/// `(achievements, achievement_groups)` (falling back to disk cache and local `UserGameStatsSchema` if offline).
pub(crate) async fn refresh_game_achievements_schema(
    app_handle: &tauri::AppHandle,
    steam_id: u32,
) -> (Vec<Achievement>, Vec<AchievementGroup>) {
    if steam_id == 0 {
        return (Vec::new(), Vec::new());
    }

    let (mut api_key, language) = {
        let state = app_handle.state::<AppState>();
        let key = state
            .steam_api_key
            .lock()
            .map(|k| k.trim().to_string())
            .unwrap_or_default();
        let lang = state
            .language
            .lock()
            .map(|l| l.clone())
            .unwrap_or_else(|_| "fr".to_string());
        (key, lang)
    };

    if api_key.is_empty() {
        dotenv::dotenv().ok();
        api_key = std::env::var("STEAM_API_KEY").unwrap_or_default();
    }

    let cache_path = appdetails_cache_path(app_handle);
    let mut cache = load_appdetails_cache(&cache_path);

    if !api_key.trim().is_empty() {
        let client = crate::achievements::steam::steam_http_client();

        if let Ok(meta) =
            fetch_steam_metadata_with_client(client, steam_id, &api_key, &language, false).await
        {
            if !meta.achievements.is_empty() {
                log::info!(
                    "[schema-refresh] Refreshed {} achievement icons/metadata from Steam for AppID {}",
                    meta.achievements.len(),
                    steam_id
                );
                let groups = if meta.achievement_groups.is_empty() {
                    crate::achievements::stats_schema::schema_groups_for_app(steam_id)
                } else {
                    meta.achievement_groups.clone()
                };
                let entry = cache.entry(steam_id).or_default();
                entry.achievements = meta.achievements.clone();
                entry.achievement_groups = groups.clone();
                entry.schema_version = ACHIEVEMENT_SCHEMA_CACHE_VERSION;
                entry.language = Some(language.clone());
                entry.fetched_at = now_unix();
                save_appdetails_cache(&cache_path, &cache);
                return (meta.achievements, groups);
            }
        }
    }

    let cached = cache.get(&steam_id);
    let mut achs = cached.map(|c| c.achievements.clone()).unwrap_or_default();
    let mut groups = cached
        .map(|c| c.achievement_groups.clone())
        .unwrap_or_default();
    if groups.is_empty() {
        groups = crate::achievements::stats_schema::schema_groups_for_app(steam_id);
    }
    if !achs.is_empty() {
        crate::achievements::stats_schema::enrich_achievements_with_schema(&mut achs, steam_id);
    }
    (achs, groups)
}

pub(crate) fn merge_schema_with_local(
    schema: Vec<Achievement>,
    local: &[Achievement],
) -> Vec<Achievement> {
    let local_map: HashMap<String, &Achievement> = local
        .iter()
        .map(|a| (a.key.trim().to_lowercase(), a))
        .collect();
    let mut seen_schema_keys: HashSet<String> = HashSet::new();

    let mut merged: Vec<Achievement> = schema
        .into_iter()
        .map(|s| {
            let key = s.key.trim().to_lowercase();
            seen_schema_keys.insert(key.clone());

            if let Some(live) = local_map.get(&key) {
                Achievement {
                    key: s.key,
                    name: if s.name.is_empty() {
                        live.name.clone()
                    } else {
                        s.name
                    },
                    unlocked: live.unlocked,
                    icon: if s.icon.is_empty() {
                        normalize_steam_icon_url(&live.icon)
                    } else {
                        normalize_steam_icon_url(&s.icon)
                    },
                    icon_gray: if s.icon_gray.is_empty() {
                        normalize_steam_icon_url(&live.icon_gray)
                    } else {
                        normalize_steam_icon_url(&s.icon_gray)
                    },
                    unlocked_time: live.unlocked_time,
                    rarity: live.rarity.clone(),
                    completionpercentage: if s.completionpercentage.is_empty() {
                        live.completionpercentage.clone()
                    } else {
                        s.completionpercentage.clone()
                    },
                    desc: if s.desc.is_empty() {
                        live.desc.clone()
                    } else {
                        s.desc
                    },
                    hidden: s.hidden,
                    progress: live.progress,
                    max_progress: live.max_progress,
                    groupid: if s.groupid != 0 {
                        s.groupid
                    } else {
                        live.groupid
                    },
                    archived: s.archived || live.archived,
                    note: live.note.clone().or(s.note),
                    tags: if live.tags.is_empty() {
                        s.tags
                    } else {
                        live.tags.clone()
                    },
                }
            } else {
                Achievement {
                    icon: normalize_steam_icon_url(&s.icon),
                    icon_gray: normalize_steam_icon_url(&s.icon_gray),
                    ..s
                }
            }
        })
        .collect();

    for ach in local {
        let key = ach.key.trim().to_lowercase();
        if !seen_schema_keys.contains(&key) {
            let mut cloned = ach.clone();
            cloned.icon = normalize_steam_icon_url(&cloned.icon);
            cloned.icon_gray = normalize_steam_icon_url(&cloned.icon_gray);
            merged.push(cloned);
        }
    }

    merged
}

/// Plan B: Queries SteamGridDB (`GET /api/v2/games/steam/{steam_id}`) to retrieve the official
/// game title when Steam `appdetails` is rate-limited or unavailable.
pub async fn fetch_sgdb_game_name(
    client: &reqwest::Client,
    steam_id: u32,
    api_key: &str,
) -> Option<String> {
    if api_key.trim().is_empty() {
        return None;
    }
    let url = format!(
        "https://www.steamgriddb.com/api/v2/games/steam/{}",
        steam_id
    );
    let resp = client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key.trim()))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json = resp.json::<serde_json::Value>().await.ok()?;
    let name = json["data"]["name"].as_str()?.trim();
    if is_valid_game_name(name) {
        Some(name.to_string())
    } else {
        None
    }
}

pub(crate) async fn enrich_games_with_steam(
    games: &mut Vec<Game>,
    api_key: &str,
    steam_id: &str,
    language: &str,
    app_handle: &tauri::AppHandle,
) {
    if api_key.trim().is_empty() || games.is_empty() {
        return;
    }

    let cache_path = appdetails_cache_path(app_handle);
    let mut appdetails_cache = load_appdetails_cache(&cache_path);
    let mut cache_dirty = false;

    // Allow up to 8 concurrent Steam metadata tasks using the shared pooled HTTP client
    const STEAM_METADATA_CONCURRENCY: usize = 8;

    let client = crate::achievements::steam::steam_http_client();
    let api_key_str = api_key.to_string();
    let steam_id_str = steam_id.to_string();
    let language_str = language.to_string();

    let jobs: Vec<(u32, SourceType, Vec<Achievement>, bool, bool)> = games
        .iter()
        .filter_map(|game| {
            let sid = game.steam_id?;
            let cached = appdetails_cache.get(&sid);
            let has_cached_name = cached.is_some_and(|c| is_valid_game_name(&c.name));
            let lang_matches = cached.is_some_and(|c| {
                c.language
                    .as_deref()
                    .is_some_and(|l| l.eq_ignore_ascii_case(language))
            });
            let has_valid_schema = cached.is_some_and(|c| {
                c.schema_version >= ACHIEVEMENT_SCHEMA_CACHE_VERSION
                    && !c.achievements.is_empty()
                    && c.achievements.iter().all(|a| a.icon.starts_with("http"))
            });
            // Skip GetGameAchievements & appdetails entirely on cache hit matching language & icons
            let need_metadata = !(has_cached_name && lang_matches && has_valid_schema);
            // Only query `store.steampowered.com/api/appdetails` when we do not yet have
            // a valid cached name on disk!
            let need_appdetails = !has_cached_name;
            Some((
                sid,
                game.source.clone(),
                game.achievements.clone(),
                need_metadata,
                need_appdetails,
            ))
        })
        .collect();

    let updates = stream::iter(jobs.into_iter().map(
        |(steam_id, source, local_state, need_metadata, need_appdetails)| {
            let api_key = api_key_str.clone();
            let steam_id_inner = steam_id_str.clone();
            let language = language_str.clone();
            async move {
                let metadata = if need_metadata {
                    fetch_steam_metadata_with_client(
                        client,
                        steam_id,
                        &api_key,
                        &language,
                        need_appdetails,
                    )
                    .await
                    .ok()
                } else {
                    None
                };

                let player_achievements_res = if !steam_id_inner.is_empty() {
                    Some(
                        fetch_player_achievements(&api_key, &steam_id_inner, steam_id, &language)
                            .await,
                    )
                } else {
                    None
                };

                (
                    steam_id,
                    source,
                    local_state,
                    metadata,
                    player_achievements_res,
                )
            }
        },
    ))
    .buffer_unordered(STEAM_METADATA_CONCURRENCY)
    .collect::<Vec<_>>()
    .await;

    let results = updates;

    for game in games.iter_mut() {
        let Some(steam_id) = game.steam_id else {
            continue;
        };
        let source = game.source.clone();

        let Some(res) = results.iter().find(|r| r.0 == steam_id) else {
            continue;
        };

        let (_, _, local_state, metadata, player_achievements_res) = res;

        if let Some(Err(err)) = player_achievements_res {
            if matches!(
                source,
                SourceType::Emulator(crate::achievements::models::Emulator::Steam)
            ) {
                log::warn!(
                    "[enrich] Steam API error for AppID {}: {}. Achievements may be missing.",
                    steam_id,
                    err
                );
            }
        }

        let live_achievements = metadata
            .as_ref()
            .map(|m| m.achievements.clone())
            .unwrap_or_default();
        let live_groups = metadata
            .as_ref()
            .map(|m| m.achievement_groups.clone())
            .unwrap_or_default();
        let used_live_schema = !live_achievements.is_empty();
        let schema_source = if used_live_schema {
            live_achievements
        } else {
            appdetails_cache
                .get(&steam_id)
                .map(|c| c.achievements.clone())
                .unwrap_or_default()
        };
        let mut groups_source = if used_live_schema {
            live_groups
        } else {
            appdetails_cache
                .get(&steam_id)
                .map(|c| c.achievement_groups.clone())
                .unwrap_or_default()
        };
        let mut merged_achievements = merge_schema_with_local(schema_source, local_state);
        if groups_source.is_empty() && steam_id > 0 {
            groups_source = crate::achievements::stats_schema::schema_groups_for_app(steam_id);
        }
        if !used_live_schema && steam_id > 0 {
            crate::achievements::stats_schema::enrich_achievements_with_schema(
                &mut merged_achievements,
                steam_id,
            );
        }

        if let Some(Ok(pa)) = player_achievements_res {
            for (key, info) in pa {
                if let Some(ach) = merged_achievements.iter_mut().find(|a| &a.key == key) {
                    if info.unlocked {
                        ach.unlocked = true;
                        ach.unlocked_time = Some(info.unlock_time);
                    }
                    if !info.name.is_empty() {
                        ach.name = info.name.clone();
                    }
                    if !info.description.is_empty() {
                        ach.desc = info.description.clone();
                    }
                } else {
                    merged_achievements.push(Achievement {
                        key: key.clone(),
                        name: if info.name.is_empty() {
                            key.clone()
                        } else {
                            info.name.clone()
                        },
                        unlocked: info.unlocked,
                        unlocked_time: Some(info.unlock_time),
                        desc: info.description.clone(),
                        ..Default::default()
                    });
                }
            }
        }

        game.achievements = merged_achievements;
        game.achievements_total = game.achievements.len() as u32;
        game.achievement_groups = groups_source;

        let mut cache_entry = appdetails_cache.get(&steam_id).cloned().unwrap_or_default();
        let mut entry_dirty = false;

        // If `game.name` already has a valid name (e.g. from GetOwnedGames) and cache doesn't,
        // seed the cache immediately so we never lose it!
        if is_valid_game_name(&game.name) && !is_valid_game_name(&cache_entry.name) {
            cache_entry.name = game.name.trim().to_string();
            entry_dirty = true;
        }

        if let Some(meta) = metadata {
            if is_valid_game_name(&meta.name) {
                game.name = meta.name.clone();
                if !meta.genres.is_empty() {
                    game.genres = meta.genres.clone();
                    cache_entry.genres = meta.genres.clone();
                }
                game.header_image_url = if !meta.header_image_url.is_empty() {
                    meta.header_image_url.clone()
                } else {
                    format!(
                        "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/header.jpg",
                        steam_id
                    )
                };
                if !meta.game_icon_url.is_empty() {
                    game.game_icon = meta.game_icon_url.clone();
                    cache_entry.game_icon_url = meta.game_icon_url.clone();
                }
                game.background_image_url = if !meta.background_image_url.is_empty() {
                    meta.background_image_url.clone()
                } else {
                    format!(
                        "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/library_hero.jpg",
                        steam_id
                    )
                };

                cache_entry.name = meta.name.clone();
                if !meta.header_image_url.is_empty() {
                    cache_entry.header_image_url = meta.header_image_url.clone();
                }
                if !meta.background_image_url.is_empty() {
                    cache_entry.background_image_url = meta.background_image_url.clone();
                }
                entry_dirty = true;
            } else if is_valid_game_name(&cache_entry.name) {
                // Never overwrite a valid game.name with a fallback, and restore from cache if needed
                if !is_valid_game_name(&game.name) {
                    game.name = cache_entry.name.clone();
                }
                if game.genres.is_empty() && !cache_entry.genres.is_empty() {
                    game.genres = cache_entry.genres.clone();
                }
                if game.header_image_url.is_empty() {
                    game.header_image_url = if !cache_entry.header_image_url.is_empty() {
                        cache_entry.header_image_url.clone()
                    } else {
                        format!(
                            "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/header.jpg",
                            steam_id
                        )
                    };
                }
                if game.game_icon.is_empty() && !cache_entry.game_icon_url.is_empty() {
                    game.game_icon = cache_entry.game_icon_url.clone();
                }
                if game.background_image_url.is_empty() {
                    game.background_image_url = if !cache_entry.background_image_url.is_empty() {
                        cache_entry.background_image_url.clone()
                    } else {
                        format!(
                            "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/library_hero.jpg",
                            steam_id
                        )
                    };
                }
            }

            if !meta.achievements.is_empty() {
                cache_entry.achievements = meta.achievements.clone();
                cache_entry.achievement_groups = meta.achievement_groups.clone();
                cache_entry.schema_version = ACHIEVEMENT_SCHEMA_CACHE_VERSION;
                entry_dirty = true;
            }
            if is_valid_game_name(&cache_entry.name)
                && cache_entry
                    .language
                    .as_deref()
                    .is_none_or(|l| !l.eq_ignore_ascii_case(language))
            {
                cache_entry.language = Some(language.to_string());
                entry_dirty = true;
            }
        } else if is_valid_game_name(&cache_entry.name) {
            if !is_valid_game_name(&game.name) {
                game.name = cache_entry.name.clone();
            }
            if game.genres.is_empty() && !cache_entry.genres.is_empty() {
                game.genres = cache_entry.genres.clone();
            }
            if !cache_entry.header_image_url.is_empty() {
                game.header_image_url = cache_entry.header_image_url.clone();
            }
            if game.game_icon.is_empty() && !cache_entry.game_icon_url.is_empty() {
                game.game_icon = cache_entry.game_icon_url.clone();
            }
            if game.background_image_url.is_empty() && !cache_entry.background_image_url.is_empty()
            {
                game.background_image_url = cache_entry.background_image_url.clone();
            }
            if game.steamgrid_icon_url.is_empty() && !cache_entry.steamgrid_icon_url.is_empty() {
                game.steamgrid_icon_url = cache_entry.steamgrid_icon_url.clone();
            }
        }

        if game.header_image_url.is_empty() {
            game.header_image_url = format!(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/header.jpg",
                steam_id
            );
        }
        if game.background_image_url.is_empty() {
            game.background_image_url = format!(
                "https://cdn.cloudflare.steamstatic.com/steam/apps/{}/library_hero.jpg",
                steam_id
            );
        }

        if entry_dirty {
            cache_entry.fetched_at = now_unix();
            appdetails_cache.insert(steam_id, cache_entry);
            cache_dirty = true;
        }

        log::info!(
            "[enrich] '{}' (AppID: {}) — {} achievements",
            game.name,
            steam_id,
            game.achievements_total
        );
    }

    if cache_dirty {
        save_appdetails_cache(&cache_path, &appdetails_cache);
    }
}

async fn fetch_sgdb_icon(
    client: &reqwest::Client,
    steam_id: u32,
    api_key: &str,
    styles: &str,
) -> Option<String> {
    let url = format!(
        "https://www.steamgriddb.com/api/v2/icons/steam/{}?styles={}&dimensions=256",
        steam_id, styles
    );

    match client
        .get(&url)
        .header("Authorization", format!("Bearer {}", api_key))
        .send()
        .await
    {
        Ok(resp) => match resp.json::<serde_json::Value>().await {
            Ok(json) => {
                if let Some(data) = json["data"].as_array() {
                    if !data.is_empty() {
                        if let Some(icon_url) = data[0]["thumb"].as_str() {
                            return Some(icon_url.to_string());
                        }
                    }
                }
                None
            }
            Err(_) => None,
        },
        Err(_) => None,
    }
}

fn local_file_to_asset_url(path: &Path) -> String {
    let canonical = dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let raw = canonical.to_string_lossy();
    let mut encoded = String::with_capacity(raw.len() + 16);
    for b in raw.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*b as char);
            }
            _ => {
                encoded.push('%');
                encoded.push_str(&format!("{:02X}", b));
            }
        }
    }
    #[cfg(windows)]
    {
        format!("http://asset.localhost/{}", encoded)
    }
    #[cfg(not(windows))]
    {
        format!("asset://localhost/{}", encoded)
    }
}

pub async fn apply_steamgriddb_icons(
    games: &mut [Game],
    api_key: &str,
    app_handle: &tauri::AppHandle,
) {
    if api_key.trim().is_empty() || games.is_empty() {
        return;
    }

    const SGDB_CONCURRENCY: usize = 6;

    let client = crate::achievements::steam::steam_http_client();
    let api_key = api_key.trim().to_string();

    let cache_path = appdetails_cache_path(app_handle);
    let mut appdetails_cache = load_appdetails_cache(&cache_path);
    let mut cache_dirty = false;

    let custom_icons_dir = app_handle
        .path()
        .app_data_dir()
        .ok()
        .map(|d| d.join("custom_icons"));

    static SGDB_MISSING_CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashSet<String>>,
    > = std::sync::OnceLock::new();
    let sgdb_missing_cache = SGDB_MISSING_CACHE
        .get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    let missing_snapshot: std::collections::HashSet<String> = sgdb_missing_cache
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    let mut targets: Vec<(u32, usize, bool, bool)> = Vec::new();
    for (idx, game) in games.iter_mut().enumerate() {
        let mut has_local_custom_icon = false;
        if let Some(ref dir) = custom_icons_dir {
            let custom_icon_path = dir.join(format!("{}.png", game.id));
            if custom_icon_path.is_file() {
                if game.steamgrid_icon_url.trim().is_empty() {
                    game.steamgrid_icon_url = local_file_to_asset_url(&custom_icon_path);
                }
                has_local_custom_icon = true;
                if let Some(sid) = game.steam_id {
                    if let Some(entry) = appdetails_cache.get_mut(&sid) {
                        if !entry.custom_icon_copied {
                            entry.custom_icon_copied = true;
                            cache_dirty = true;
                        }
                    }
                }
            }
        }

        let Some(sid) = game.steam_id else {
            continue;
        };

        if !has_local_custom_icon && game.steamgrid_icon_url.trim().is_empty() {
            if let Some(cached_url) = appdetails_cache
                .get(&sid)
                .map(|c| c.steamgrid_icon_url.trim())
                .filter(|u| !u.is_empty())
            {
                game.steamgrid_icon_url = cached_url.to_string();
            }
        }

        let need_icon = !has_local_custom_icon
            && game.steamgrid_icon_url.trim().is_empty()
            && !missing_snapshot.contains(&game.id);
        let need_name = !is_valid_game_name(&game.name);
        if need_icon || need_name {
            targets.push((sid, idx, need_icon, need_name));
        }
    }

    let updates = stream::iter(targets.into_iter().map(
        |(steam_id, index, need_icon, need_name)| {
            let api_key = api_key.clone();
            async move {
                let icon_url = if need_icon {
                    let official = fetch_sgdb_icon(client, steam_id, &api_key, "official").await;
                    if official.is_some() {
                        official
                    } else {
                        fetch_sgdb_icon(client, steam_id, &api_key, "").await
                    }
                } else {
                    None
                };

                // Plan B: fetch game title from SteamGridDB if Steam appdetails failed/rate-limited
                let sgdb_name = if need_name {
                    fetch_sgdb_game_name(client, steam_id, &api_key).await
                } else {
                    None
                };

                (index, steam_id, need_icon, icon_url, sgdb_name)
            }
        },
    ))
    .buffer_unordered(SGDB_CONCURRENCY)
    .collect::<Vec<_>>()
    .await;

    for (index, steam_id, queried_icon, icon_url, sgdb_name) in updates {
        if let Some(url) = icon_url {
            games[index].steamgrid_icon_url = url.clone();
            let entry = appdetails_cache.entry(steam_id).or_default();
            if entry.steamgrid_icon_url != url {
                entry.steamgrid_icon_url = url;
                entry.fetched_at = now_unix();
                cache_dirty = true;
            }
        } else if queried_icon {
            if let Ok(mut missing) = sgdb_missing_cache.lock() {
                missing.insert(games[index].id.clone());
            }
        }
        if let Some(name) = sgdb_name {
            if !is_valid_game_name(&games[index].name) {
                log::info!(
                    "[SGDB Plan B] Resolved game name for AppID {} -> '{}'",
                    steam_id,
                    name
                );
                games[index].name = name.clone();
            }
            let entry = appdetails_cache.entry(steam_id).or_default();
            if !is_valid_game_name(&entry.name) {
                entry.name = name;
                entry.fetched_at = now_unix();
                cache_dirty = true;
            }
        }
    }

    if cache_dirty {
        save_appdetails_cache(&cache_path, &appdetails_cache);
    }

    // Final safety fallback: if any game still has an empty name (both Steam & SGDB failed),
    // display "AppID <id>" in memory ONLY without ever saving that placeholder to disk cache.
    for game in games.iter_mut() {
        if game.name.trim().is_empty() {
            if let Some(sid) = game.steam_id {
                game.name = format!("AppID {}", sid);
            } else {
                game.name = game.id.clone();
            }
        }
    }
}

fn register_all_shortcuts(
    app: &tauri::AppHandle,
    screenshot_str: &str,
    hud_str: &str,
) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

    let parse_opt = |s: &str| -> Result<Option<Shortcut>, String> {
        let trimmed = s.trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
            return Ok(None);
        }
        trimmed
            .parse::<Shortcut>()
            .map(Some)
            .map_err(|e| format!("Invalid shortcut format '{}': {}", trimmed, e))
    };

    let shot = parse_opt(screenshot_str)?;
    let hud = parse_opt(hud_str)?;

    let _ = app.global_shortcut().unregister_all();

    if let Some(s) = shot {
        app.global_shortcut()
            .register(s)
            .map_err(|e| format!("Failed to register shortcut: {}", e))?;
    }
    if let Some(h) = hud {
        if shot != Some(h) {
            app.global_shortcut()
                .register(h)
                .map_err(|e| format!("Failed to register HUD shortcut: {}", e))?;
        }
    }
    Ok(())
}

#[tauri::command]
fn update_screenshot_shortcut(app: tauri::AppHandle, shortcut_str: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let prev = state
        .screenshot_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "F12".to_string());
    let hud = state
        .hud_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Alt+A".to_string());

    if let Err(err) = register_all_shortcuts(&app, &shortcut_str, &hud) {
        let _ = register_all_shortcuts(&app, &prev, &hud);
        return Err(err);
    }
    if let Ok(mut guard) = state.screenshot_shortcut.lock() {
        *guard = shortcut_str;
    }
    Ok(())
}

#[tauri::command]
fn update_hud_shortcut(app: tauri::AppHandle, shortcut_str: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let shot = state
        .screenshot_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "F12".to_string());
    let prev = state
        .hud_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Alt+A".to_string());

    if let Err(err) = register_all_shortcuts(&app, &shot, &shortcut_str) {
        let _ = register_all_shortcuts(&app, &shot, &prev);
        return Err(err);
    }
    if let Ok(mut guard) = state.hud_shortcut.lock() {
        *guard = shortcut_str;
    }
    Ok(())
}

#[tauri::command]
fn register_shortcuts(
    app: tauri::AppHandle,
    screenshot_str: String,
    hud_str: String,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let prev_shot = state
        .screenshot_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "F12".to_string());
    let prev_hud = state
        .hud_shortcut
        .lock()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Alt+A".to_string());

    if let Err(err) = register_all_shortcuts(&app, &screenshot_str, &hud_str) {
        let _ = register_all_shortcuts(&app, &prev_shot, &prev_hud);
        return Err(err);
    }
    if let Ok(mut guard) = state.screenshot_shortcut.lock() {
        *guard = screenshot_str;
    }
    if let Ok(mut guard) = state.hud_shortcut.lock() {
        *guard = hud_str;
    }
    Ok(())
}

#[tauri::command]
async fn enable_autostart(_app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        if cfg!(debug_assertions) {
            return Err("Cannot enable autostart from a debug build. Use a release build (cargo tauri build).".to_string());
        }

        use winreg::enums::*;
        use winreg::RegKey;
        let path = std::env::current_exe().map_err(|e| e.to_string())?;
        let path = dunce::canonicalize(path).map_err(|e| e.to_string())?;
        let path_str = path.to_string_lossy().to_string();
        let cmd = format!("\"{}\" --minimized", path_str);
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                KEY_WRITE,
            )
            .map_err(|e| e.to_string())?;
        key.set_value("Accolade", &cmd).map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_autostart::ManagerExt;
        _app.autolaunch().enable().map_err(|e| format!("{}", e))
    }
}

#[tauri::command]
async fn disable_autostart(_app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                KEY_WRITE,
            )
            .map_err(|e| e.to_string())?;
        let _ = key.delete_value("Accolade");
        Ok(())
    }
    #[cfg(not(windows))]
    {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch().disable().map_err(|e| format!("{}", e))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let hud_match = app
                            .state::<AppState>()
                            .hud_shortcut
                            .lock()
                            .ok()
                            .and_then(|s| {
                                s.trim()
                                    .parse::<tauri_plugin_global_shortcut::Shortcut>()
                                    .ok()
                            })
                            .is_some_and(|h| &h == shortcut);

                        if hud_match {
                            overlay::raise(app);
                            let _ = app.emit_to(overlay::OVERLAY_LABEL, "toggle-hud", ());
                        } else {
                            log::info!("[Shortcut] Native Triggered!");
                            // Capture off the event loop so the UI/overlay never stalls
                            let app = app.clone();
                            std::thread::spawn(move || {
                                match screenshots::capture_screenshot(&app, None, None) {
                                    Ok(filename) => {
                                        log::info!(
                                            "[Shortcut] Manual screenshot captured: {}",
                                            filename
                                        );
                                        let _ = app.emit("screenshot-taken", filename);
                                    }
                                    Err(e) => {
                                        log::error!("[Shortcut] Manual screenshot failed: {}", e)
                                    }
                                }
                            });
                        }
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_store::Builder::default().build())
        .setup(|app| {
            let args: Vec<String> = std::env::args().collect();
            let is_minimized = args.contains(&"--minimized".to_string());

            if !is_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                }
            }

            dotenv::dotenv().ok();

            let api_key = std::env::var("STEAM_API_KEY").unwrap_or_default();
            let sgdb_key = std::env::var("STEAMGRIDDB_API_KEY").unwrap_or_default();

            let quit_i =
                tauri::menu::MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&quit_i])?;

            let _tray = tauri::tray::TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Accolade")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    if event.id.as_ref() == "quit" {
                        app.exit(0);
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(window) = tray.app_handle().get_webview_window("main") {
                            let is_visible = window.is_visible().unwrap_or(false);
                            if is_visible {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            app.manage(AppState {
                games: Mutex::new(Vec::new()),
                games_cache_loaded: (Mutex::new(false), Condvar::new()),
                steam_api_key: Mutex::new(api_key),
                sgdb_api_key: Mutex::new(sgdb_key),
                ra_username: Mutex::new(String::new()),
                ra_api_key: Mutex::new(String::new()),
                language: Mutex::new("fr".to_string()),
                running_game: Mutex::new(None),
                screenshot_shortcut: Mutex::new("F12".to_string()),
                hud_shortcut: Mutex::new("Alt+A".to_string()),
                is_syncing: AtomicBool::new(false),
            });

            // Warm games_cache.json and user_data.json off the main thread so cold boot shows the library immediately
            let cache_app = app.handle().clone();
            std::thread::spawn(move || {
                let path = games_cache_path(&cache_app);
                let cached = load_games_cache(&path);
                let _ = user_data::load_user_data(&cache_app);
                let state = cache_app.state::<AppState>();
                if !cached.is_empty() {
                    if let Ok(mut games) = state.games.lock() {
                        if games.is_empty() {
                            *games = cached;
                        }
                    }
                }
                let (lock, cvar) = &state.games_cache_loaded;
                if let Ok(mut loaded) = lock.lock() {
                    *loaded = true;
                    cvar.notify_all();
                };
            });

            // Defer secondary WebView2 overlay creation until after the main window renders
            let overlay_app = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(350));
                let handle = overlay_app.clone();
                let _ = overlay_app.run_on_main_thread(move || {
                    if let Err(e) = overlay::ensure_overlay_window(&handle) {
                        log::warn!("[overlay] Failed to create overlay window: {}", e);
                    }
                });
            });

            let app_handle = app.handle().clone();
            watcher::start(app_handle);
            game_detector::start(app.handle().clone());
            discord_rpc::start(app.handle().clone());
            replay::start(app.handle().clone());

            if cfg!(debug_assertions) && !is_minimized {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::test_achievement_notif,
            commands::test_progress_notif,
            commands::get_default_search_paths,
            commands::get_achievements,
            commands::get_achievements_by_id,
            commands::get_all_games,
            commands::sync_steam_metadata,
            commands::get_steam_user,
            commands::get_steam_owned_games,
            commands::fetch_friend_steam_profile,
            commands::extract_game_theme_color,
            commands::export_to_json,
            commands::export_to_pdf,
            commands::get_profiles_dir,
            commands::open_profiles_dir,
            commands::exit_app,
            commands::is_launched_minimized,
            commands::hide_app,
            commands::toggle_game_favorite,
            commands::add_game_tag,
            commands::remove_game_tag,
            commands::capture_automatic_screenshot,
            commands::capture_manual_screenshot,
            commands::get_screenshots,
            commands::delete_screenshot,
            commands::open_screenshots_dir,
            commands::auto_group_games,
            commands::get_pinned_achievements,
            commands::get_all_pinned_achievements,
            commands::read_json_file,
            commands::get_custom_sounds,
            commands::import_custom_sound,
            commands::capture_replay_clip,
            commands::create_backup_zip,
            commands::restore_backup_zip,
            commands::set_manual_playtime,
            commands::set_achievement_state,
            commands::set_achievement_note,
            commands::set_achievement_tags,
            commands::get_profile_showcase,
            commands::set_profile_showcase,
            commands::get_play_sessions,
            hltb::get_hltb_data,
            hltb::get_cached_hltb_data,
            hltb::set_custom_hltb_data,
            commands::toggle_pinned_achievement,
            overlay::raise_overlay,
            commands::get_hud_data,
            game_detector::get_running_game,
            register_shortcuts,
            update_screenshot_shortcut,
            update_hud_shortcut,
            enable_autostart,
            disable_autostart
        ])
        .run(tauri::generate_context!("tauri.conf.json"))
        .expect("error while running tauri application")
}

pub mod achievements;
pub mod capture;
pub mod color;
pub mod commands;
pub mod discord_rpc;
pub mod emulators;
pub mod game_detector;
pub mod hltb;
pub mod overlay;
pub mod replay;
pub mod screenshots;
pub mod user_data;
pub mod watcher;
