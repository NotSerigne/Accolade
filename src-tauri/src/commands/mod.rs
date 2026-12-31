// src-tauri/src/commands/mod.rs
use crate::achievements::models::{Achievement, Emulator, Game};
use crate::achievements::steam::{
    fetch_owned_games, fetch_player_achievements, fetch_recently_played_games, fetch_steam_user,
    get_local_steam_appids, is_valid_game_name, parse_steam_identifier, resolve_vanity_url,
    OwnedGame, PlayerAchievementInfo, SteamIdentifier, SteamUser,
};
use crate::user_data::{
    load_user_data, sanitize_profile_showcase, save_user_data, ManualAchievementOverride,
    PlaySession, ProfileShowcase, UserData,
};
use crate::{apply_steamgriddb_icons, enrich_games_with_steam, AppState};
use futures::stream::{self, StreamExt};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

struct SyncGuard<'a>(&'a AtomicBool);
impl<'a> Drop for SyncGuard<'a> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
pub fn test_achievement_notif(app_handle: tauri::AppHandle) {
    crate::watcher::emit_test_notification(&app_handle);
}

#[tauri::command]
pub fn test_progress_notif(app_handle: tauri::AppHandle) {
    crate::watcher::emit_test_progress_notification(&app_handle);
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct DefaultSearchPath {
    pub emulator: String,
    pub path: String,
    pub exists: bool,
}

fn format_emulator_label(emulator: &Emulator) -> &'static str {
    match emulator {
        Emulator::Goldberg => "Goldberg",
        Emulator::Empress => "Empress",
        Emulator::OnlineFix => "OnlineFix",
        Emulator::Rune => "RUNE",
        Emulator::Codex => "CODEX",
        Emulator::Tenoke => "TENOKE",
        Emulator::Flt => "FLT",
        Emulator::Ali213 => "ALI213",
        Emulator::SmartSteamEmu => "SmartSteamEmu",
        Emulator::CreamApi => "CreamAPI",
        Emulator::Steam => "Steam",
    }
}

fn normalize_search_path_key(raw: &str) -> String {
    let unified = raw.trim().replace('\\', "/");
    let stripped = unified.trim_end_matches('/');
    if stripped.is_empty() && !unified.is_empty() {
        "/".to_string()
    } else {
        stripped.to_lowercase()
    }
}

#[tauri::command]
pub fn get_default_search_paths() -> Vec<DefaultSearchPath> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut results: Vec<DefaultSearchPath> = Vec::new();

    for parser in crate::emulators::default_parsers() {
        let emulator = format_emulator_label(&parser.emulator()).to_string();
        for loc in parser.known_locations() {
            let raw = loc.to_string_lossy();
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = normalize_search_path_key(trimmed);
            if !seen.insert(key) {
                continue;
            }
            results.push(DefaultSearchPath {
                emulator: emulator.clone(),
                path: trimmed.to_string(),
                exists: loc.is_dir(),
            });
        }
    }

    results.sort_by(|a, b| {
        b.exists
            .cmp(&a.exists)
            .then_with(|| a.emulator.to_lowercase().cmp(&b.emulator.to_lowercase()))
            .then_with(|| a.path.to_lowercase().cmp(&b.path.to_lowercase()))
    });

    results
}

pub(crate) fn apply_manual_overrides_to_list(
    game_id: &str,
    achievements: &mut [Achievement],
    user_data: &UserData,
) {
    let overrides = user_data.manual_achievements.get(game_id);
    let metas = user_data.achievement_meta.get(game_id);

    for ach in achievements.iter_mut() {
        let key_lower = ach.key.trim().to_lowercase();
        if let Some(ov) = overrides.and_then(|map| map.get(&key_lower)) {
            ach.unlocked = ov.unlocked;
            ach.unlocked_time = if ov.unlocked { ov.unlocked_time } else { None };
        }
        let meta = metas.and_then(|map| map.get(&key_lower));
        ach.note = meta.and_then(|m| m.note.clone());
        ach.tags = meta.map(|m| m.tags.clone()).unwrap_or_default();
    }
}

#[tauri::command]
pub async fn get_achievements(
    game: Game,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<Vec<Achievement>, String> {
    let game_id = game.id.clone();
    let steam_id = game.steam_id;
    let fallback_schema = game.achievements.clone();
    let mut achs = crate::achievements::get_achievements_for_game(game, &state).await;

    if let Some(sid) = steam_id.filter(|&id| id > 0) {
        let stored_schema = state
            .games
            .lock()
            .ok()
            .and_then(|gs| {
                gs.iter()
                    .find(|g| g.id == game_id)
                    .map(|g| g.achievements.clone())
            })
            .unwrap_or(fallback_schema);

        if crate::needs_achievement_schema_refresh(&stored_schema, &achs) {
            log::info!(
                "[get_achievements] New or icon-missing achievements detected for '{}' (AppID {}) — refreshing Steam schema",
                game_id,
                sid
            );
            let (refreshed, refreshed_groups) =
                crate::refresh_game_achievements_schema(&app_handle, sid).await;
            let base_schema = if !refreshed.is_empty() {
                refreshed
            } else {
                stored_schema
            };
            achs = crate::merge_schema_with_local(base_schema, &achs);
            if let Ok(mut gs) = state.games.lock() {
                if let Some(stored_game) = gs.iter_mut().find(|g| g.id == game_id) {
                    stored_game.achievements = achs.clone();
                    stored_game.achievements_total = achs.len() as u32;
                    if !refreshed_groups.is_empty() {
                        stored_game.achievement_groups = refreshed_groups;
                    } else if stored_game.achievement_groups.is_empty() {
                        stored_game.achievement_groups =
                            crate::achievements::stats_schema::schema_groups_for_app(sid);
                    }
                }
            }
        } else if !stored_schema.is_empty() {
            achs = crate::merge_schema_with_local(stored_schema, &achs);
        }
    }

    let user_data = load_user_data(&app_handle);
    apply_manual_overrides_to_list(&game_id, &mut achs, &user_data);
    Ok(achs)
}

fn wait_for_games_cache(state: &AppState) {
    let (lock, cvar) = &state.games_cache_loaded;
    if let Ok(guard) = lock.lock() {
        if !*guard {
            let _ = cvar.wait_timeout_while(guard, std::time::Duration::from_secs(2), |&mut done| {
                !done
            });
        }
    }
}

fn mark_games_cache_loaded(state: &AppState) {
    let (lock, cvar) = &state.games_cache_loaded;
    if let Ok(mut loaded) = lock.lock() {
        *loaded = true;
        cvar.notify_all();
    }
}

#[tauri::command]
pub async fn get_achievements_by_id(
    game_id: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<Vec<Achievement>, String> {
    wait_for_games_cache(&state);

    let game = state
        .games
        .lock()
        .map_err(|_| "Impossible de verrouiller les jeux".to_string())?
        .iter()
        .find(|g| g.id == game_id)
        .cloned()
        .ok_or_else(|| format!("Game not found: {}", game_id))?;

    let is_steam = matches!(
        game.source,
        crate::achievements::models::SourceType::Emulator(Emulator::Steam)
    );

    if is_steam
        && !game.achievements.is_empty()
        && !crate::needs_achievement_schema_refresh(&game.achievements, &game.achievements)
    {
        let mut achs = game.achievements;
        let user_data = load_user_data(&app_handle);
        apply_manual_overrides_to_list(&game_id, &mut achs, &user_data);
        return Ok(achs);
    }

    let steam_id = game.steam_id;
    let fallback_schema = game.achievements.clone();
    let mut achs = match game.source {
        crate::achievements::models::SourceType::Emulator(Emulator::Steam) => Vec::new(),
        crate::achievements::models::SourceType::Emulator(_) => {
            tauri::async_runtime::spawn_blocking(move || crate::achievements::match_emulator(game))
                .await
                .map_err(|e| e.to_string())?
        }
        crate::achievements::models::SourceType::RetroAchievements => {
            crate::achievements::get_achievements_for_game(game, &state).await
        }
        crate::achievements::models::SourceType::Custom => game.achievements,
    };

    if let Some(sid) = steam_id.filter(|&id| id > 0) {
        let stored_schema = state
            .games
            .lock()
            .ok()
            .and_then(|gs| {
                gs.iter()
                    .find(|g| g.id == game_id)
                    .map(|g| g.achievements.clone())
            })
            .unwrap_or(fallback_schema);

        if crate::needs_achievement_schema_refresh(&stored_schema, &achs)
            || (is_steam && stored_schema.is_empty())
        {
            log::info!(
                "[get_achievements_by_id] New or icon-missing achievements detected for '{}' (AppID {}) — refreshing Steam schema",
                game_id,
                sid
            );
            let (refreshed, refreshed_groups) =
                crate::refresh_game_achievements_schema(&app_handle, sid).await;
            let base_schema = if !refreshed.is_empty() {
                refreshed
            } else {
                stored_schema
            };
            achs = crate::merge_schema_with_local(base_schema, &achs);
            if let Ok(mut gs) = state.games.lock() {
                if let Some(stored_game) = gs.iter_mut().find(|g| g.id == game_id) {
                    stored_game.achievements = achs.clone();
                    stored_game.achievements_total = achs.len() as u32;
                    if !refreshed_groups.is_empty() {
                        stored_game.achievement_groups = refreshed_groups;
                    } else if stored_game.achievement_groups.is_empty() {
                        stored_game.achievement_groups =
                            crate::achievements::stats_schema::schema_groups_for_app(sid);
                    }
                }
            }
        } else if !stored_schema.is_empty() {
            achs = crate::merge_schema_with_local(stored_schema, &achs);
        }
    }

    let user_data = load_user_data(&app_handle);
    apply_manual_overrides_to_list(&game_id, &mut achs, &user_data);
    Ok(achs)
}

fn enrich_games_with_user_data(games: &mut [Game], user_data: &UserData) {
    for game in games.iter_mut() {
        game.is_favorite = user_data.favorites.contains(&game.id);
        if let Some(tags) = user_data.tags.get(&game.id) {
            game.tags = tags.clone();
        }
        if let Some(&secs) = user_data.playtime_seconds.get(&game.id) {
            game.playtime_seconds = game.playtime_seconds.max(secs);
        }
        apply_manual_overrides_to_list(&game.id, &mut game.achievements, user_data);
    }
}

#[tauri::command]
pub fn toggle_game_favorite(
    game_id: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<bool, String> {
    let mut games = state
        .games
        .lock()
        .map_err(|_| "Impossible de verrouiller les jeux")?;
    let mut user_data = load_user_data(&app_handle);

    let mut is_favorite = false;
    if user_data.favorites.contains(&game_id) {
        user_data.favorites.remove(&game_id);
    } else {
        user_data.favorites.insert(game_id.clone());
        is_favorite = true;
    }

    if let Some(game) = games.iter_mut().find(|g| g.id == game_id) {
        game.is_favorite = is_favorite;
    }

    save_user_data(&app_handle, &user_data)?;
    Ok(is_favorite)
}

#[tauri::command]
pub fn add_game_tag(
    game_id: String,
    tag: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let mut games = state
        .games
        .lock()
        .map_err(|_| "Impossible de verrouiller les jeux")?;
    let mut user_data = load_user_data(&app_handle);

    let tags = user_data
        .tags
        .entry(game_id.clone())
        .or_insert_with(Vec::new);
    if !tags.contains(&tag) {
        tags.push(tag);
    }

    if let Some(game) = games.iter_mut().find(|g| g.id == game_id) {
        game.tags = user_data.tags.get(&game.id).cloned().unwrap_or_default();
    }

    save_user_data(&app_handle, &user_data)?;
    Ok(())
}

#[tauri::command]
pub fn remove_game_tag(
    game_id: String,
    tag: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let mut games = state
        .games
        .lock()
        .map_err(|_| "Impossible de verrouiller les jeux")?;
    let mut user_data = load_user_data(&app_handle);

    if let Some(tags) = user_data.tags.get_mut(&game_id) {
        tags.retain(|t| t != &tag);
    }

    if let Some(game) = games.iter_mut().find(|g| g.id == game_id) {
        game.tags = user_data.tags.get(&game.id).cloned().unwrap_or_default();
    }

    save_user_data(&app_handle, &user_data)?;
    Ok(())
}

#[tauri::command]
pub fn get_all_games(state: tauri::State<'_, AppState>, app_handle: tauri::AppHandle) -> Vec<Game> {
    wait_for_games_cache(&state);
    let user_data = load_user_data(&app_handle);
    let mut games = state
        .games
        .lock()
        .map(|gs| {
            gs.iter()
                .filter(|g| !g.id.is_empty() && g.achievements_total > 0)
                .cloned()
                .collect::<Vec<Game>>()
        })
        .unwrap_or_default();

    enrich_games_with_user_data(&mut games, &user_data);

    log::debug!("[cmd] get_all_games returning {} games", games.len());
    games
}

#[tauri::command]
pub async fn get_steam_user(
    api_key: String,
    steam_id: String,
) -> Result<Option<SteamUser>, String> {
    fetch_steam_user(&api_key, &steam_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_steam_owned_games(
    api_key: String,
    steam_id: String,
    language: String,
) -> Result<Vec<OwnedGame>, String> {
    fetch_owned_games(&api_key, &steam_id, &language)
        .await
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct FriendSteamProfile {
    pub user: SteamUser,
    pub games: Vec<Game>,
}

fn build_friend_game(
    mut friend_game: Game,
    playtime_seconds: u64,
    pa_map: &HashMap<String, PlayerAchievementInfo>,
) -> Game {
    friend_game.is_favorite = false;
    friend_game.tags = Vec::new();
    friend_game.path_buf = None;
    friend_game.playtime_seconds = playtime_seconds;

    let lower_map: HashMap<String, &PlayerAchievementInfo> = pa_map
        .iter()
        .map(|(k, v)| (k.trim().to_lowercase(), v))
        .collect();

    for ach in &mut friend_game.achievements {
        ach.unlocked = false;
        ach.unlocked_time = None;
        ach.progress = None;
        ach.max_progress = None;
        ach.note = None;
        ach.tags.clear();

        let key_lower = ach.key.trim().to_lowercase();
        if let Some(info) = lower_map.get(&key_lower) {
            if info.unlocked {
                ach.unlocked = true;
                ach.unlocked_time = if info.unlock_time > 0 {
                    Some(info.unlock_time)
                } else {
                    None
                };
            }
        }
    }

    friend_game.achievements_total = friend_game.achievements.len() as u32;
    friend_game
}

#[tauri::command]
pub async fn fetch_friend_steam_profile(
    identifier: String,
    api_key: Option<String>,
    language: Option<String>,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<FriendSteamProfile, String> {
    let mut effective_api_key = api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            state
                .steam_api_key
                .lock()
                .map(|k| k.trim().to_string())
                .unwrap_or_default()
        });
    if effective_api_key.is_empty() {
        dotenv::dotenv().ok();
        effective_api_key = std::env::var("STEAM_API_KEY")
            .unwrap_or_default()
            .trim()
            .to_string();
    }
    if effective_api_key.is_empty() {
        return Err("MISSING_API_KEY".to_string());
    }

    let effective_language = language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            state
                .language
                .lock()
                .map(|l| {
                    let trimmed = l.trim();
                    if trimmed.is_empty() {
                        "fr".to_string()
                    } else {
                        trimmed.to_string()
                    }
                })
                .unwrap_or_else(|_| "fr".to_string())
        });

    let friend_steam_id = match parse_steam_identifier(&identifier)? {
        SteamIdentifier::SteamId64(id) => id,
        SteamIdentifier::Vanity(vanity) => {
            resolve_vanity_url(&effective_api_key, &vanity).await?
        }
    };

    let user = fetch_steam_user(&effective_api_key, &friend_steam_id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "PROFILE_NOT_FOUND".to_string())?;

    if user.communityvisibilitystate != Some(3) {
        return Err("PROFILE_PRIVATE".to_string());
    }

    let local_steam_games: Vec<Game> = get_all_games(state, app_handle)
        .into_iter()
        .filter(|g| g.steam_id.is_some_and(|sid| sid > 0))
        .collect();

    if local_steam_games.is_empty() {
        return Ok(FriendSteamProfile {
            user,
            games: Vec::new(),
        });
    }

    let (owned_res, recent_res) = futures::join!(
        fetch_owned_games(&effective_api_key, &friend_steam_id, &effective_language),
        fetch_recently_played_games(&effective_api_key, &friend_steam_id)
    );

    let mut friend_owned_playtime: HashMap<u32, u64> = HashMap::new();
    if let Ok(owned) = owned_res {
        for og in owned {
            let secs = og.playtime_forever.unwrap_or(0).saturating_mul(60);
            friend_owned_playtime
                .entry(og.appid)
                .and_modify(|cur| *cur = (*cur).max(secs))
                .or_insert(secs);
        }
    }
    if let Ok(recent) = recent_res {
        for rg in recent {
            let secs = rg.playtime_forever.unwrap_or(0).saturating_mul(60);
            friend_owned_playtime
                .entry(rg.appid)
                .and_modify(|cur| *cur = (*cur).max(secs))
                .or_insert(secs);
        }
    }

    let candidates: Vec<Game> = if !friend_owned_playtime.is_empty() {
        local_steam_games
            .into_iter()
            .filter(|g| {
                g.steam_id
                    .is_some_and(|sid| friend_owned_playtime.contains_key(&sid))
            })
            .collect()
    } else {
        local_steam_games
    };

    let fetched = stream::iter(candidates.into_iter().filter_map(|local_game| {
        let appid = local_game.steam_id?;
        let api_key = effective_api_key.clone();
        let steam_id = friend_steam_id.clone();
        let lang = effective_language.clone();
        Some(async move {
            let res = fetch_player_achievements(&api_key, &steam_id, appid, &lang).await;
            (local_game, appid, res)
        })
    }))
    .buffer_unordered(8)
    .collect::<Vec<_>>()
    .await;

    let mut saw_private_error = false;
    let mut success_count: usize = 0;
    let mut friend_games: Vec<Game> = Vec::new();

    for (local_game, appid, res) in fetched {
        match res {
            Ok(pa_map) => {
                success_count += 1;
                let playtime = friend_owned_playtime.get(&appid).copied().unwrap_or(0);
                friend_games.push(build_friend_game(local_game, playtime, &pa_map));
            }
            Err(err) => {
                if err.to_lowercase().contains("profile is not public") {
                    saw_private_error = true;
                }
            }
        }
    }

    if success_count == 0 && saw_private_error {
        return Err("PROFILE_PRIVATE".to_string());
    }

    friend_games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(FriendSteamProfile {
        user,
        games: friend_games,
    })
}

#[tauri::command]
pub async fn extract_game_theme_color(image_url: String) -> Result<String, String> {
    crate::color::extract_dominant_color(&image_url)
        .await
        .ok_or_else(|| "Failed to extract color".to_string())
}

#[tauri::command]
pub fn auto_group_games(
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<(), String> {
    let mut games_lock = state
        .games
        .lock()
        .map_err(|_| "Impossible de verrouiller les jeux")?;
    let mut user_data = load_user_data(&app_handle);

    let mut series_map: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();

    // 1. Group by Series (Name similarity)
    for game in games_lock.iter() {
        let name = game.name.to_lowercase();
        // Extract base name by removing suffixes and numbers
        let base_name = if let Some(idx) = name.find(':') {
            name[..idx].trim().to_string()
        } else if let Some(idx) = name.find(" - ") {
            name[..idx].trim().to_string()
        } else {
            let mut n = name.clone();
            // Remove common suffixes
            for suffix in &[
                " remastered",
                " goty",
                " deluxe",
                " edition",
                " anthology",
                " bundle",
                " collection",
            ] {
                if n.ends_with(suffix) {
                    n = n[..n.len() - suffix.len()].to_string();
                }
            }
            // Remove trailing numbers and whitespace
            while n
                .chars()
                .last()
                .map(|c| c.is_numeric() || c.is_whitespace())
                .unwrap_or(false)
            {
                n.pop();
            }
            n.trim().to_string()
        };

        if base_name.len() > 3 {
            series_map
                .entry(base_name)
                .or_default()
                .push(game.id.clone());
        }
    }

    for (series, ids) in series_map {
        if ids.len() > 1 {
            // Title case the series name for the tag
            let tag = series
                .split_whitespace()
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        None => String::new(),
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");

            for id in ids {
                let tags = user_data.tags.entry(id).or_insert_with(Vec::new);
                if !tags.contains(&tag) {
                    tags.push(tag.clone());
                }
            }
        }
    }

    // 2. Group by Genre
    for game in games_lock.iter() {
        for genre in &game.genres {
            let tags = user_data
                .tags
                .entry(game.id.clone())
                .or_insert_with(Vec::new);
            if !tags.contains(genre) {
                tags.push(genre.clone());
            }
        }
    }

    // Update current games in memory
    for game in games_lock.iter_mut() {
        if let Some(tags) = user_data.tags.get(&game.id) {
            game.tags = tags.clone();
        }
    }

    save_user_data(&app_handle, &user_data)?;
    Ok(())
}

#[tauri::command]
pub async fn export_to_json(
    app_handle: tauri::AppHandle,
    data: String,
    filename: String,
) -> Result<String, String> {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let profiles_dir = app_dir.join("profiles");

    if !profiles_dir.exists() {
        std::fs::create_dir_all(&profiles_dir).map_err(|e| e.to_string())?;
    }

    let file_path = profiles_dir.join(filename);
    std::fs::write(&file_path, data).map_err(|e| e.to_string())?;

    Ok(file_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn get_profiles_dir(app_handle: tauri::AppHandle) -> Result<String, String> {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let profiles_dir = app_dir.join("profiles");

    if !profiles_dir.exists() {
        std::fs::create_dir_all(&profiles_dir).map_err(|e| e.to_string())?;
    }

    Ok(profiles_dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn open_profiles_dir(app_handle: tauri::AppHandle) -> Result<(), String> {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let profiles_dir = app_dir.join("profiles");

    if !profiles_dir.exists() {
        std::fs::create_dir_all(&profiles_dir).map_err(|e| e.to_string())?;
    }

    tauri_plugin_opener::OpenerExt::opener(&app_handle)
        .open_path(profiles_dir.to_string_lossy().to_string(), None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn export_to_pdf(
    app_handle: tauri::AppHandle,
    title: String,
    content: String,
    filename: String,
) -> Result<String, String> {
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;
    let profiles_dir = app_dir.join("profiles");

    if !profiles_dir.exists() {
        std::fs::create_dir_all(&profiles_dir).map_err(|e| e.to_string())?;
    }

    let file_path = profiles_dir.join(filename);

    // Load fonts - try multiple locations
    let mut font_dir = std::path::PathBuf::from("static/fonts");

    if !font_dir.exists() {
        font_dir = std::path::PathBuf::from("../static/fonts");
    }

    if !font_dir.exists() {
        // Fallback for packaged app
        if let Ok(res_dir) = app_handle.path().resource_dir() {
            // Try different possible resource structures in the bundle
            let possible_paths = [
                res_dir.join("static").join("fonts"),
                res_dir.join("fonts"),
                res_dir.join("_up_").join("static").join("fonts"),
            ];

            for path in possible_paths {
                if path.exists() {
                    font_dir = path;
                    break;
                }
            }
        }
    }

    if !font_dir.exists() {
        let current_dir = std::env::current_dir().unwrap_or_default();
        let res_dir_path = app_handle
            .path()
            .resource_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "Unknown".to_string());

        return Err(format!(
            "Dossier fonts introuvable (recherche dans static/fonts). \nExploration : \n- Dossier actuel : {:?}\n- Dossier ressources : {}\n\nVeuillez vous assurer que 'static/fonts' est inclus dans le bundle.",
            current_dir, res_dir_path
        ));
    }

    let font_family = genpdf::fonts::from_files(&font_dir, "Roboto", None).map_err(|e| {
        let abs_path = std::fs::canonicalize(&font_dir).unwrap_or(font_dir.clone());
        format!(
            "Erreur lors du chargement des polices dans {:?}: {}",
            abs_path, e
        )
    })?;

    let mut doc = genpdf::Document::new(font_family);
    doc.set_title(title.clone());

    let mut decorator = genpdf::SimplePageDecorator::new();
    decorator.set_margins(10);
    doc.set_page_decorator(decorator);

    use genpdf::Element as _;
    let title_style = genpdf::style::Style::new().with_font_size(18).bold();
    doc.push(genpdf::elements::Text::new(title).styled(title_style));

    doc.push(genpdf::elements::Break::new(1.5));

    for line in content.lines() {
        doc.push(genpdf::elements::Text::new(line));
    }
    doc.render_to_file(&file_path).map_err(|e| e.to_string())?;

    Ok(file_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn exit_app(app_handle: tauri::AppHandle) {
    app_handle.exit(0);
}

#[tauri::command]
pub fn is_launched_minimized() -> bool {
    std::env::args().any(|a| a == "--minimized")
}

#[tauri::command]
pub fn hide_app(app_handle: tauri::AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
pub(crate) async fn sync_steam_metadata(
    api_key: String,
    steam_id: String,
    ra_username: String,
    ra_api_key: String,
    sgdb_api_key: String,
    language: String,
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
) -> Result<Vec<Game>, String> {
    if state
        .is_syncing
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        log::info!("[sync] Sync already in progress — skipping duplicate call");
        return Ok(get_all_games(state, app_handle));
    }
    let _sync_guard = SyncGuard(&state.is_syncing);

    dotenv::dotenv().ok();
    let mut effective_api_key = api_key.trim().to_string();
    if effective_api_key.is_empty() {
        effective_api_key = std::env::var("STEAM_API_KEY").unwrap_or_default();
    }

    let sgdb_key = if !sgdb_api_key.trim().is_empty() {
        sgdb_api_key.trim().to_string()
    } else {
        std::env::var("STEAMGRIDDB_API_KEY").unwrap_or_default()
    };

    log::info!(
        "[sync] Start. steam_id='{}', language='{}', api_key_len={}, sgdb_key_len={}",
        steam_id,
        language,
        effective_api_key.len(),
        sgdb_key.len()
    );

    if effective_api_key.is_empty() {
        log::warn!("[sync] No Steam API key found in parameters or env.");
    }

    {
        let mut key = state
            .steam_api_key
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la cle API"))?;
        *key = effective_api_key.clone();

        let mut sgdb = state
            .sgdb_api_key
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la cle API SGDB"))?;
        *sgdb = sgdb_key.clone();

        let mut ra_u = state
            .ra_username
            .lock()
            .map_err(|_| String::from("Impossible d'acceder au pseudo RA"))?;
        *ra_u = ra_username.clone();

        let mut ra_k = state
            .ra_api_key
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la cle API RA"))?;
        *ra_k = ra_api_key.clone();

        let mut lang = state
            .language
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la langue"))?;
        *lang = language.clone();
    }

    wait_for_games_cache(&state);
    let mut cloned_games: Vec<Game> = {
        let gs = state
            .games
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la liste des jeux"))?;
        gs.clone()
    };
    log::debug!("[sync] Initial state has {} games", cloned_games.len());

    let local_games = tauri::async_runtime::spawn_blocking(|| {
        crate::emulators::game_scanner(crate::emulators::default_parsers())
    })
    .await
    .unwrap_or_default();

    let mut existing_ids: HashSet<String> = cloned_games.iter().map(|g| g.id.clone()).collect();
    let mut added_local = 0;

    for lg in local_games {
        if !existing_ids.contains(&lg.id) {
            cloned_games.push(lg.clone());
            existing_ids.insert(lg.id.clone());
            added_local += 1;
        } else if let Some(existing) = cloned_games.iter_mut().find(|g| g.id == lg.id) {
            let merged =
                crate::merge_schema_with_local(existing.achievements.clone(), &lg.achievements);
            existing.achievements_total = merged.len() as u32;
            existing.achievements = merged;
            if existing.achievement_groups.is_empty() && !lg.achievement_groups.is_empty() {
                existing.achievement_groups = lg.achievement_groups;
            }
        }
    }
    if added_local > 0 {
        log::info!("[sync] Added {} new local cracked games", added_local);
    }

    let mut added_steam_games = false;
    if !steam_id.trim().is_empty() && !effective_api_key.is_empty() {
        let steam_ids: Vec<&str> = steam_id
            .split(',')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        for s_id in steam_ids {
            log::info!("[sync] Fetching Steam library for {}", s_id);

            match fetch_steam_user(&effective_api_key, s_id).await {
                Ok(Some(profile)) if profile.communityvisibilitystate == Some(3) => {}
                Ok(Some(profile)) => {
                    log::info!(
                        "[sync] Skipping Steam library for {}: profile is not public (visibility state {:?})",
                        s_id,
                        profile.communityvisibilitystate
                    );
                    continue;
                }
                Ok(None) => {
                    log::warn!(
                        "[sync] Skipping Steam library for {}: profile was not found",
                        s_id
                    );
                    continue;
                }
                Err(err) => {
                    log::warn!(
                        "[sync] Skipping Steam library for {}: unable to verify profile visibility: {}",
                        s_id,
                        err
                    );
                    continue;
                }
            }

            let mut all_owned = Vec::new();

            // 1 & 2. Owned games + Recently played (fetched concurrently)
            let (owned_res, recent_res) = futures::join!(
                fetch_owned_games(&effective_api_key, s_id, &language),
                fetch_recently_played_games(&effective_api_key, s_id)
            );
            if let Ok(owned) = owned_res {
                all_owned.extend(owned);
            }
            if let Ok(recent) = recent_res {
                for rg in recent {
                    if !all_owned.iter().any(|og| og.appid == rg.appid) {
                        all_owned.push(rg);
                    }
                }
            }

            // 3. Local userdata scan (covers all family shared games played on this machine)
            let local_appids = get_local_steam_appids(s_id);
            for appid in local_appids {
                if !all_owned.iter().any(|og| og.appid == appid) {
                    all_owned.push(OwnedGame {
                        appid,
                        name: None,
                        img_icon_url: None,
                        playtime_forever: None,
                    });
                }
            }

            log::info!(
                "[sync] Found {} potential games for {}",
                all_owned.len(),
                s_id
            );

            let mut added_count = 0;
            for og in all_owned {
                let game_id = format!("steam_{}", og.appid);
                let steam_playtime_secs = og.playtime_forever.unwrap_or(0).saturating_mul(60);
                let clean_og_name = og
                    .name
                    .as_deref()
                    .filter(|n| is_valid_game_name(n))
                    .map(|n| n.to_string())
                    .unwrap_or_default();

                if !existing_ids.contains(&game_id) {
                    cloned_games.push(Game {
                        name: clean_og_name,
                        id: game_id.clone(),
                        steam_id: Some(og.appid),
                        game_icon: og.img_icon_url.clone().unwrap_or_default(),
                        steamgrid_icon_url: String::new(),
                        header_image_url: format!(
                            "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
                            og.appid
                        ),
                        background_image_url: String::new(),
                        achievements_total: 0,
                        achievements: Vec::new(),
                        path_buf: None,
                        source: crate::achievements::models::SourceType::Emulator(Emulator::Steam),
                        genres: Vec::new(),
                        is_favorite: false,
                        tags: Vec::new(),
                        playtime_seconds: steam_playtime_secs,
                        achievement_groups: Vec::new(),
                    });
                    existing_ids.insert(game_id);
                    added_count += 1;
                    added_steam_games = true;
                } else {
                    if let Some(existing) = cloned_games.iter_mut().find(|g| g.id == game_id) {
                        if steam_playtime_secs > 0 {
                            existing.playtime_seconds =
                                existing.playtime_seconds.max(steam_playtime_secs);
                        }
                        if !is_valid_game_name(&existing.name) && !clean_og_name.is_empty() {
                            existing.name = clean_og_name;
                        }
                    }
                }
            }
            log::info!("[sync] Added {} new Steam games for {}", added_count, s_id);
        }
    }

    if added_steam_games || added_local > 0 {
        if let Ok(mut games) = state.games.lock() {
            *games = cloned_games.clone();
        }
    }

    // RetroAchievements Sync
    if !ra_username.trim().is_empty() && !ra_api_key.trim().is_empty() {
        log::info!("[sync] Fetching RetroAchievements games");
        let ra_provider =
            crate::achievements::providers::retroachievements::RetroAchievementsProvider::new(
                ra_username.clone(),
                ra_api_key.clone(),
            );
        use crate::achievements::providers::AchievementProvider;
        match ra_provider.fetch_games().await {
            Ok(ra_games) => {
                log::info!("[sync] Found {} RetroAchievements games", ra_games.len());
                for rg in ra_games {
                    if !existing_ids.contains(&rg.id) {
                        cloned_games.push(rg.clone());
                        existing_ids.insert(rg.id);
                    }
                }
            }
            Err(e) => log::warn!("[sync] RetroAchievements sync failed: {}", e),
        }
    }

    if !effective_api_key.is_empty() {
        log::info!(
            "[sync] Enriching {} games with Steam metadata",
            cloned_games.len()
        );
        let main_steam_id = steam_id.split(',').next().unwrap_or("").trim();
        enrich_games_with_steam(
            &mut cloned_games,
            &effective_api_key,
            main_steam_id,
            &language,
            &app_handle,
        )
        .await;
    }

    if !sgdb_key.is_empty() {
        log::info!(
            "[sync] Enriching with SteamGridDB (key len: {})",
            sgdb_key.len()
        );
        apply_steamgriddb_icons(&mut cloned_games, &sgdb_key, &app_handle).await;
    }

    // Ensure every game has a displayable in-memory fallback name if all sources failed
    for g in cloned_games.iter_mut() {
        if !is_valid_game_name(&g.name) {
            if let Some(sid) = g.steam_id {
                g.name = format!("AppID {}", sid);
            } else if g.name.trim().is_empty() {
                g.name = g.id.clone();
            }
        }
    }

    let mut filtered_games: Vec<Game> = cloned_games
        .into_iter()
        .filter(|g| !g.id.is_empty() && g.achievements_total > 0)
        .collect();

    let mut user_data = load_user_data(&app_handle);
    let mut user_data_dirty = false;
    for g in &filtered_games {
        if g.playtime_seconds > 0 {
            let entry = user_data.playtime_seconds.entry(g.id.clone()).or_insert(0);
            if g.playtime_seconds > *entry {
                *entry = g.playtime_seconds;
                user_data_dirty = true;
            }
        }
    }
    if user_data_dirty {
        let _ = save_user_data(&app_handle, &user_data);
    }

    enrich_games_with_user_data(&mut filtered_games, &user_data);

    {
        let mut games = state
            .games
            .lock()
            .map_err(|_| String::from("Impossible d'acceder a la liste des jeux"))?;
        *games = filtered_games.clone();
        log::info!("[sync] State updated with {} games", games.len());
    }
    mark_games_cache_loaded(&state);
    crate::save_games_cache_async(&app_handle, filtered_games.clone());

    log::info!("[sync] Done — returning {} games", filtered_games.len());
    Ok(filtered_games)
}

#[tauri::command]
pub async fn capture_automatic_screenshot(
    app_handle: tauri::AppHandle,
    game_id: String,
    ach_key: String,
) -> Result<String, String> {
    log::info!(
        "[Command] Automatic screenshot requested from overlay for game: {}, ach: {}",
        game_id,
        ach_key
    );
    tauri::async_runtime::spawn_blocking(move || {
        match crate::screenshots::capture_screenshot(&app_handle, Some(&game_id), Some(&ach_key)) {
            Ok(filename) => {
                log::info!("[Command] Automatic screenshot captured: {}", filename);
                let _ = tauri::Emitter::emit(&app_handle, "screenshot-taken", filename.clone());
                Ok(filename)
            }
            Err(e) => {
                log::error!("[Command] Automatic screenshot failed: {}", e);
                Err(e)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn capture_manual_screenshot(app_handle: tauri::AppHandle) -> Result<String, String> {
    log::info!("[Command] Manual screenshot requested via button");
    tauri::async_runtime::spawn_blocking(move || {
        match crate::screenshots::capture_screenshot(&app_handle, None, None) {
            Ok(filename) => {
                log::info!("[Command] Manual screenshot captured: {}", filename);
                let _ = tauri::Emitter::emit(&app_handle, "screenshot-taken", filename.clone());
                Ok(filename)
            }
            Err(e) => {
                log::error!("[Command] Manual screenshot failed: {}", e);
                Err(e)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_screenshots(
    app_handle: tauri::AppHandle,
) -> Result<Vec<crate::screenshots::ScreenshotInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::screenshots::list_screenshots(&app_handle))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_screenshot(app_handle: tauri::AppHandle, filename: String) -> Result<(), String> {
    let mut path = crate::screenshots::get_screenshots_dir(&app_handle);
    path.push(filename);
    if path.exists() {
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
        crate::screenshots::invalidate_cache();
    }
    Ok(())
}

#[tauri::command]
pub fn open_screenshots_dir(app_handle: tauri::AppHandle) -> Result<(), String> {
    let path = crate::screenshots::get_screenshots_dir(&app_handle);
    tauri_plugin_opener::OpenerExt::opener(&app_handle)
        .open_path(path.to_string_lossy().to_string(), None::<String>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_pinned_achievements(app_handle: tauri::AppHandle, game_id: String) -> Vec<String> {
    load_user_data(&app_handle)
        .pinned_achievements
        .remove(&game_id)
        .unwrap_or_default()
}

#[tauri::command]
pub fn toggle_pinned_achievement(
    app_handle: tauri::AppHandle,
    game_id: String,
    ach_key: String,
) -> Result<Vec<String>, String> {
    let mut user_data = load_user_data(&app_handle);
    let pins = user_data
        .pinned_achievements
        .entry(game_id.clone())
        .or_default();
    let wanted = ach_key.trim().to_lowercase();
    if let Some(pos) = pins.iter().position(|k| k.trim().to_lowercase() == wanted) {
        pins.remove(pos);
    } else {
        pins.push(ach_key);
    }
    let updated = pins.clone();
    save_user_data(&app_handle, &user_data)?;
    let _ = tauri::Emitter::emit(
        &app_handle,
        "pinned-achievements-updated",
        serde_json::json!({ "game_id": game_id, "pins": updated }),
    );
    Ok(updated)
}

#[derive(serde::Serialize, Clone)]
pub struct HudData {
    pub game_id: String,
    pub game_name: String,
    pub achievements: Vec<Achievement>,
    pub pinned_keys: Vec<String>,
    pub remaining_hours: Option<f32>,
}

#[tauri::command]
pub fn get_hud_data(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    fallback_game_id: Option<String>,
) -> Option<HudData> {
    let running = state.running_game.lock().ok().and_then(|g| g.clone());
    let games = state.games.lock().ok()?;
    let user_data = load_user_data(&app_handle);

    let target = running
        .as_ref()
        .and_then(|r| {
            games.iter().find(|g| {
                r.game_id.as_ref().is_some_and(|id| &g.id == id) || g.steam_id == Some(r.app_id)
            })
        })
        .or_else(|| {
            fallback_game_id
                .as_ref()
                .and_then(|id| games.iter().find(|g| &g.id == id))
        })
        .or_else(|| {
            // Fall back to the first game that has at least one pinned achievement.
            games.iter().find(|g| {
                user_data
                    .pinned_achievements
                    .get(&g.id)
                    .is_some_and(|p| !p.is_empty())
            })
        })?;

    let pinned_keys = user_data
        .pinned_achievements
        .get(&target.id)
        .cloned()
        .unwrap_or_default();

    let mut achievements = target.achievements.clone();
    apply_manual_overrides_to_list(&target.id, &mut achievements, &user_data);

    let playtime_seconds = user_data
        .playtime_seconds
        .get(&target.id)
        .copied()
        .unwrap_or(target.playtime_seconds);
    let hltb_cache = crate::hltb::get_cached_hltb_data(app_handle.clone());
    let remaining_hours = hltb_cache.get(&target.id).and_then(|h| {
        crate::hltb::compute_remaining_completionist_hours(h.completionist_hours, playtime_seconds)
    });

    Some(HudData {
        game_id: target.id.clone(),
        game_name: if target.name.is_empty() {
            target.id.clone()
        } else {
            target.name.clone()
        },
        achievements,
        pinned_keys,
        remaining_hours,
    })
}

#[tauri::command]
pub fn get_all_pinned_achievements(
    app_handle: tauri::AppHandle,
) -> std::collections::HashMap<String, Vec<String>> {
    load_user_data(&app_handle).pinned_achievements
}

#[tauri::command]
pub fn read_json_file(path: String) -> Result<String, String> {
    let trimmed = path.trim();
    if !trimmed.to_ascii_lowercase().ends_with(".json") {
        return Err("Only .json files are allowed".to_string());
    }
    std::fs::read_to_string(trimmed).map_err(|e| e.to_string())
}

#[derive(serde::Serialize, Clone)]
pub struct CustomSoundInfo {
    pub filename: String,
    pub path: String,
}

fn custom_sounds_dir(app_handle: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("sounds");
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

#[tauri::command]
pub fn get_custom_sounds(app_handle: tauri::AppHandle) -> Vec<CustomSoundInfo> {
    let Ok(dir) = custom_sounds_dir(&app_handle) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase());
            if !matches!(
                ext.as_deref(),
                Some("mp3") | Some("wav") | Some("ogg") | Some("m4a")
            ) {
                continue;
            }
            let Some(fname) = p.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let path_str = p.to_string_lossy().trim_start_matches(r"\\?\").to_string();
            out.push(CustomSoundInfo {
                filename: fname.to_string(),
                path: path_str,
            });
        }
    }
    out.sort_by(|a, b| a.filename.to_lowercase().cmp(&b.filename.to_lowercase()));
    out
}

#[tauri::command]
pub fn import_custom_sound(
    app_handle: tauri::AppHandle,
    source_path: String,
) -> Result<CustomSoundInfo, String> {
    let src = std::path::Path::new(source_path.trim());
    if !src.is_file() {
        return Err("Source audio file not found".to_string());
    }
    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase());
    if !matches!(
        ext.as_deref(),
        Some("mp3") | Some("wav") | Some("ogg") | Some("m4a")
    ) {
        return Err("Unsupported audio format (use .mp3, .wav, .ogg, or .m4a)".to_string());
    }
    let filename = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Invalid file name".to_string())?
        .to_string();
    let dest = custom_sounds_dir(&app_handle)?.join(&filename);
    std::fs::copy(src, &dest).map_err(|e| e.to_string())?;
    let path_str = dest
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    Ok(CustomSoundInfo {
        filename,
        path: path_str,
    })
}

#[tauri::command]
pub async fn capture_replay_clip(app_handle: tauri::AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        crate::replay::flush_replay_gif(&app_handle, None, None)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn create_backup_zip(
    app_handle: tauri::AppHandle,
    dest_path: String,
) -> Result<String, String> {
    use std::io::{Read, Write};
    let file = std::fs::File::create(&dest_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    // 1. Add Accolade app_data_dir config/sounds/user_data
    if let Ok(app_dir) = app_handle.path().app_data_dir() {
        for fname in [
            "user_data.json",
            "settings.json",
            "steam_appdetails_cache.json",
            "hltb_cache.json",
        ] {
            let p = app_dir.join(fname);
            if p.is_file() {
                if let Ok(mut f) = std::fs::File::open(&p) {
                    let mut buf = Vec::new();
                    if f.read_to_end(&mut buf).is_ok() {
                        let _ = zip.start_file(format!("accolade/{}", fname), options);
                        let _ = zip.write_all(&buf);
                    }
                }
            }
        }
        let sounds_dir = app_dir.join("sounds");
        if sounds_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&sounds_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                            if let Ok(mut f) = std::fs::File::open(&p) {
                                let mut buf = Vec::new();
                                if f.read_to_end(&mut buf).is_ok() {
                                    let _ = zip
                                        .start_file(format!("accolade/sounds/{}", name), options);
                                    let _ = zip.write_all(&buf);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Add local emulator achievement folders
    fn zip_dir_recursive<W: Write + std::io::Seek>(
        zip: &mut zip::ZipWriter<W>,
        base: &std::path::Path,
        current: &std::path::Path,
        prefix: &str,
        options: zip::write::SimpleFileOptions,
    ) {
        let Ok(entries) = std::fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                zip_dir_recursive(zip, base, &p, prefix, options);
            } else if p.is_file() {
                if let Ok(rel) = p.strip_prefix(base) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if let Ok(mut f) = std::fs::File::open(&p) {
                        let mut buf = Vec::new();
                        if std::io::Read::read_to_end(&mut f, &mut buf).is_ok() {
                            let _ = zip.start_file(format!("{}/{}", prefix, rel_str), options);
                            let _ = zip.write_all(&buf);
                        }
                    }
                }
            }
        }
    }

    let parsers = crate::emulators::default_parsers();
    for (idx, parser) in parsers.iter().enumerate() {
        let emu_name = format!("{:?}", parser.emulator());
        for (loc_idx, loc) in parser.known_locations().into_iter().enumerate() {
            if loc.is_dir() {
                let prefix = format!("emulators/{}_{}_{}", emu_name, idx, loc_idx);
                // Store origin path marker so restore knows where to put it back
                let _ = zip.start_file(format!("{}/__origin_path.txt", prefix), options);
                let _ = zip.write_all(loc.to_string_lossy().as_bytes());
                zip_dir_recursive(&mut zip, &loc, &loc, &prefix, options);
            }
        }
    }

    zip.finish().map_err(|e| e.to_string())?;
    Ok(dest_path)
}

#[tauri::command]
pub fn restore_backup_zip(app_handle: tauri::AppHandle, zip_path: String) -> Result<u32, String> {
    use std::io::Read;
    let file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let app_dir = app_handle
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    // First pass: collect __origin_path.txt mappings for emulator folders
    let mut origins: std::collections::HashMap<String, std::path::PathBuf> =
        std::collections::HashMap::new();
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().replace('\\', "/");
        if let Some(prefix) = name.strip_suffix("/__origin_path.txt") {
            let mut s = String::new();
            if entry.read_to_string(&mut s).is_ok() && !s.trim().is_empty() {
                origins.insert(prefix.to_string(), std::path::PathBuf::from(s.trim()));
            }
        }
    }

    let mut restored_files = 0u32;
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        if name.ends_with("/__origin_path.txt") || name.contains("..") {
            continue;
        }

        let target_path = if let Some(rel) = name.strip_prefix("accolade/") {
            Some(app_dir.join(rel))
        } else if name.starts_with("emulators/") {
            let parts: Vec<&str> = name.splitn(3, '/').collect();
            if parts.len() == 3 {
                let prefix = format!("{}/{}", parts[0], parts[1]);
                origins.get(&prefix).map(|base| base.join(parts[2]))
            } else {
                None
            }
        } else {
            None
        };

        if let Some(dest) = target_path {
            if let Some(parent) = dest.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut buf = Vec::new();
            if entry.read_to_end(&mut buf).is_ok() {
                if std::fs::write(&dest, &buf).is_ok() {
                    restored_files += 1;
                }
            }
        }
    }

    crate::user_data::invalidate_cache();
    crate::hltb::invalidate_cache();
    crate::invalidate_appdetails_cache();
    crate::invalidate_games_cache(&app_handle);

    if let Some(state) = app_handle.try_state::<AppState>() {
        let user_data = load_user_data(&app_handle);
        if let Ok(mut games) = state.games.lock() {
            for game in games.iter_mut() {
                game.tags.clear();
            }
            enrich_games_with_user_data(&mut games, &user_data);
        }
    }

    Ok(restored_files)
}

#[tauri::command]
pub fn set_manual_playtime(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    game_id: String,
    playtime_seconds: u64,
) -> Result<u64, String> {
    let mut user_data = load_user_data(&app_handle);
    user_data
        .playtime_seconds
        .insert(game_id.clone(), playtime_seconds);
    save_user_data(&app_handle, &user_data)?;

    if let Ok(mut games) = state.games.lock() {
        if let Some(game) = games.iter_mut().find(|g| g.id == game_id) {
            game.playtime_seconds = playtime_seconds;
        }
    }

    let _ = tauri::Emitter::emit(
        &app_handle,
        "playtime-updated",
        serde_json::json!({
            "game_id": game_id,
            "playtime_seconds": playtime_seconds
        }),
    );

    Ok(playtime_seconds)
}

/// Writes an achievement's unlocked state and timestamp back to the local emulator file on disk
/// (`achievements.json`, `achievement.json`, `achievements.ini`, `user_stats.ini`, or `achievements.txt`).
pub(crate) fn write_achievement_to_emulator_file(
    path_buf: &str,
    ach_key: &str,
    unlocked: bool,
    unlocked_time: Option<u64>,
) -> Result<(), String> {
    let path = std::path::Path::new(path_buf.trim());
    if !path.is_file() {
        return Ok(());
    }

    let ts = if unlocked {
        unlocked_time.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        })
    } else {
        0
    };

    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "json" {
        let content = std::fs::read_to_string(path).unwrap_or_else(|_| "{}".to_string());
        let mut root: serde_json::Value =
            serde_json::from_str(&content).unwrap_or_else(|_| serde_json::json!({}));

        if let Some(obj) = root.as_object_mut() {
            let target_key = obj
                .keys()
                .find(|k| k.trim().eq_ignore_ascii_case(ach_key.trim()))
                .cloned()
                .unwrap_or_else(|| ach_key.trim().to_string());

            let entry = obj
                .entry(target_key)
                .or_insert_with(|| serde_json::json!({}));
            if let Some(ach_obj) = entry.as_object_mut() {
                ach_obj.insert("earned".to_string(), serde_json::Value::Bool(unlocked));
                ach_obj.insert("earned_time".to_string(), serde_json::json!(ts));
            } else {
                *entry = serde_json::json!({
                    "earned": unlocked,
                    "earned_time": ts
                });
            }

            let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
            std::fs::write(path, pretty).map_err(|e| e.to_string())?;
        }
    } else if ext == "txt" {
        let content = std::fs::read_to_string(path).unwrap_or_default();
        let wanted = ach_key.trim().to_lowercase();
        let mut lines: Vec<String> = Vec::new();
        let mut found = false;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key_part = trimmed
                .split_once(['=', ':', ' ', '\t'])
                .map(|(k, _)| k.trim())
                .unwrap_or(trimmed);
            if key_part.to_lowercase() == wanted {
                found = true;
                if unlocked {
                    lines.push(format!("{}={}", ach_key.trim(), ts));
                }
            } else {
                lines.push(line.to_string());
            }
        }
        if unlocked && !found {
            lines.push(format!("{}={}", ach_key.trim(), ts));
        }
        std::fs::write(path, lines.join("\n")).map_err(|e| e.to_string())?;
    } else if ext == "ini" {
        let mut ini = ini::Ini::load_from_file(path).unwrap_or_default();
        let wanted = ach_key.trim();

        // 1. Check TENOKE [ACHIEVEMENTS] section
        let has_tenoke_sec = ini
            .iter()
            .any(|(sec, _)| sec.is_some_and(|s| s.trim().eq_ignore_ascii_case("ACHIEVEMENTS")));

        if has_tenoke_sec {
            let val = if unlocked {
                format!("{{unlocked = true, time = {}}}", ts)
            } else {
                "false".to_string()
            };
            ini.with_section(Some("ACHIEVEMENTS")).set(wanted, val);
        } else {
            // 2. Ensure indexed in [SteamAchievements] if present (CODEX / RUNE)
            if let Some(steam_achs) = ini.section(Some("SteamAchievements")) {
                let already_indexed = steam_achs
                    .iter()
                    .any(|(_, v)| v.trim().trim_matches('"').eq_ignore_ascii_case(wanted));
                if !already_indexed {
                    let count = steam_achs.len();
                    let idx_key = format!("{:05}", count);
                    ini.with_section(Some("SteamAchievements"))
                        .set(idx_key, wanted);
                }
            }

            // Find matching section name (preserving case)
            let sec_name = ini
                .iter()
                .find_map(|(sec, _)| {
                    sec.filter(|s| s.trim().trim_matches('"').eq_ignore_ascii_case(wanted))
                        .map(|s| s.to_string())
                })
                .unwrap_or_else(|| wanted.to_string());

            let uses_have_achieved = ini
                .section(Some(&sec_name))
                .is_some_and(|p| p.get("HaveAchieved").is_some());
            let uses_lower_achieved = ini
                .section(Some(&sec_name))
                .is_some_and(|p| p.get("achieved").is_some() && p.get("Achieved").is_none());

            let mut sec = ini.with_section(Some(sec_name));
            if uses_have_achieved {
                sec.set("HaveAchieved", if unlocked { "1" } else { "0" });
                sec.set("HaveAchievedTime", ts.to_string());
            } else if uses_lower_achieved {
                sec.set("achieved", if unlocked { "true" } else { "false" });
                sec.set("timestamp", ts.to_string());
                sec.set("UnlockTime", ts.to_string());
            } else {
                sec.set("Achieved", if unlocked { "1" } else { "0" });
                sec.set("UnlockTime", ts.to_string());
            }
        }

        ini.write_to_file(path).map_err(|e| e.to_string())?;
    }

    Ok(())
}

#[tauri::command]
pub fn set_achievement_state(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    game_id: String,
    ach_key: String,
    unlocked: bool,
    unlocked_time: Option<u64>,
) -> Result<Vec<Achievement>, String> {
    let effective_time = if unlocked {
        Some(unlocked_time.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0)
        }))
    } else {
        None
    };

    // 1. Persist override in user_data.json
    let mut user_data = load_user_data(&app_handle);
    let key_lower = ach_key.trim().to_lowercase();
    user_data
        .manual_achievements
        .entry(game_id.clone())
        .or_default()
        .insert(
            key_lower.clone(),
            ManualAchievementOverride {
                unlocked,
                unlocked_time: effective_time,
            },
        );
    save_user_data(&app_handle, &user_data)?;

    // 2. Update in-memory AppState.games and write back to emulator file if path_buf exists
    let mut updated_achievements = Vec::new();
    let mut emulator_path: Option<String> = None;

    if let Ok(mut games) = state.games.lock() {
        if let Some(game) = games.iter_mut().find(|g| g.id == game_id) {
            emulator_path = game.path_buf.clone();
            for ach in game.achievements.iter_mut() {
                if ach.key.trim().to_lowercase() == key_lower {
                    ach.unlocked = unlocked;
                    ach.unlocked_time = effective_time;
                }
            }
            updated_achievements = game.achievements.clone();
        }
    }

    if let Some(ref path_buf) = emulator_path {
        if let Err(e) =
            write_achievement_to_emulator_file(path_buf, &ach_key, unlocked, effective_time)
        {
            log::warn!(
                "[set_achievement_state] Could not write to emulator file '{}': {}",
                path_buf,
                e
            );
        }
    }

    let _ = tauri::Emitter::emit(&app_handle, "achievements-updated", ());
    Ok(updated_achievements)
}

fn update_achievement_meta_and_emit<T>(
    app_handle: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    game_id: &str,
    ach_key: &str,
    mutate: impl FnOnce(&mut UserData) -> T,
) -> Result<T, String> {
    if game_id.trim().is_empty() || ach_key.trim().is_empty() {
        return Err("game_id and ach_key must not be empty".to_string());
    }

    let (result, updated_achievements) = {
        let mut games = state
            .games
            .lock()
            .map_err(|_| "Impossible de verrouiller les jeux".to_string())?;
        let mut user_data = load_user_data(app_handle);
        let result = mutate(&mut user_data);
        save_user_data(app_handle, &user_data)?;

        let updated = games.iter_mut().find(|g| g.id == game_id).map(|game| {
            apply_manual_overrides_to_list(&game.id, &mut game.achievements, &user_data);
            game.achievements.clone()
        });

        (result, updated)
    };

    if let Some(achievements) = updated_achievements {
        let _ = tauri::Emitter::emit(
            app_handle,
            "achievements-updated",
            serde_json::json!({
                "game_id": game_id,
                "achievements": achievements,
            }),
        );
    }

    Ok(result)
}

#[tauri::command]
pub fn set_achievement_note(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    game_id: String,
    ach_key: String,
    note: Option<String>,
) -> Result<Option<String>, String> {
    update_achievement_meta_and_emit(&app_handle, &state, &game_id, &ach_key, |user_data| {
        user_data.set_achievement_note(&game_id, &ach_key, note.as_deref())
    })
}

#[tauri::command]
pub fn set_achievement_tags(
    app_handle: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    game_id: String,
    ach_key: String,
    tags: Vec<String>,
) -> Result<Vec<String>, String> {
    update_achievement_meta_and_emit(&app_handle, &state, &game_id, &ach_key, |user_data| {
        user_data.set_achievement_tags(&game_id, &ach_key, &tags)
    })
}

#[tauri::command]
pub fn get_profile_showcase(app_handle: tauri::AppHandle) -> ProfileShowcase {
    sanitize_profile_showcase(load_user_data(&app_handle).profile_showcase)
}

#[tauri::command]
pub fn set_profile_showcase(
    app_handle: tauri::AppHandle,
    showcase: ProfileShowcase,
) -> Result<ProfileShowcase, String> {
    let sanitized = sanitize_profile_showcase(showcase);
    crate::user_data::update(&app_handle, |user_data| {
        user_data.profile_showcase = sanitized.clone();
        Ok(())
    })?;
    Ok(sanitized)
}

#[tauri::command]
pub fn get_play_sessions(app_handle: tauri::AppHandle) -> Vec<PlaySession> {
    let mut sessions = load_user_data(&app_handle).play_sessions;
    sessions.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    sessions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ach(key: &str) -> Achievement {
        Achievement {
            key: key.to_string(),
            name: key.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn apply_manual_overrides_populates_and_clears_notes_tags_and_unlocks() {
        let mut user_data = UserData::default();
        user_data
            .manual_achievements
            .entry("steam_10".to_string())
            .or_default()
            .insert(
                "ach_hero".to_string(),
                ManualAchievementOverride {
                    unlocked: true,
                    unlocked_time: Some(1_700_000_000),
                },
            );
        user_data.set_achievement_note("steam_10", "ACH_HERO", Some("Check shrine before boss"));
        user_data.set_achievement_tags(
            "steam_10",
            "ach_hero",
            &["Manquable".to_string(), "NG+".to_string()],
        );

        let mut list = vec![make_ach("  ACH_Hero "), make_ach("ACH_OTHER")];
        list[1].note = Some("stale note".to_string());
        list[1].tags = vec!["buggy".to_string()];

        apply_manual_overrides_to_list("steam_10", &mut list, &user_data);

        assert!(list[0].unlocked);
        assert_eq!(list[0].unlocked_time, Some(1_700_000_000));
        assert_eq!(list[0].note.as_deref(), Some("Check shrine before boss"));
        assert_eq!(list[0].tags, vec!["missable", "ngplus"]);

        assert!(!list[1].unlocked);
        assert_eq!(list[1].note, None);
        assert!(list[1].tags.is_empty());

        // Clearing note & tags clears cached Achievement fields while preserving unlock override.
        user_data.set_achievement_note("steam_10", "ach_hero", None);
        user_data.set_achievement_tags("steam_10", "ach_hero", &[]);
        apply_manual_overrides_to_list("steam_10", &mut list, &user_data);

        assert!(list[0].unlocked);
        assert_eq!(list[0].unlocked_time, Some(1_700_000_000));
        assert_eq!(list[0].note, None);
        assert!(list[0].tags.is_empty());
    }

    #[test]
    fn build_friend_game_resets_user_fields_and_maps_friend_achievements() {
        let mut ach1 = make_ach("ACH_ONE");
        ach1.unlocked = true;
        ach1.unlocked_time = Some(1_600_000_000);
        ach1.progress = Some(5.0);
        ach1.max_progress = Some(10.0);
        ach1.note = Some("my secret note".to_string());
        ach1.tags = vec!["missable".to_string()];

        let mut ach2 = make_ach("ACH_TWO");
        ach2.unlocked = true;
        ach2.unlocked_time = Some(1_600_000_500);

        let local_game = Game {
            name: "Test Game".to_string(),
            id: "steam_420".to_string(),
            steam_id: Some(420),
            game_icon: "icon.png".to_string(),
            steamgrid_icon_url: String::new(),
            header_image_url: String::new(),
            background_image_url: String::new(),
            achievements_total: 2,
            achievements: vec![ach1, ach2],
            path_buf: Some("C:\\local\\path".to_string()),
            source: crate::achievements::models::SourceType::Emulator(Emulator::Steam),
            genres: vec!["Action".to_string()],
            is_favorite: true,
            tags: vec!["RPG".to_string()],
            playtime_seconds: 9999,
            achievement_groups: Vec::new(),
        };

        let mut pa_map = HashMap::new();
        pa_map.insert(
            "ach_two".to_string(),
            PlayerAchievementInfo {
                unlocked: true,
                unlock_time: 1_710_000_000,
                name: String::new(),
                description: String::new(),
            },
        );
        pa_map.insert(
            "ACH_ONE".to_string(),
            PlayerAchievementInfo {
                unlocked: false,
                unlock_time: 0,
                name: String::new(),
                description: String::new(),
            },
        );

        let friend_game = build_friend_game(local_game, 3600, &pa_map);
        assert!(!friend_game.is_favorite);
        assert!(friend_game.tags.is_empty());
        assert_eq!(friend_game.path_buf, None);
        assert_eq!(friend_game.playtime_seconds, 3600);
        assert_eq!(friend_game.achievements_total, 2);

        assert!(!friend_game.achievements[0].unlocked);
        assert_eq!(friend_game.achievements[0].unlocked_time, None);
        assert_eq!(friend_game.achievements[0].progress, None);
        assert_eq!(friend_game.achievements[0].max_progress, None);
        assert_eq!(friend_game.achievements[0].note, None);
        assert!(friend_game.achievements[0].tags.is_empty());

        assert!(friend_game.achievements[1].unlocked);
        assert_eq!(
            friend_game.achievements[1].unlocked_time,
            Some(1_710_000_000)
        );
    }
}
