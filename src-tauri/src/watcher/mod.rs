// src-tauri/src/watcher/mod.rs
use crate::achievements::match_emulator;
use crate::achievements::models::{Achievement, Game};
use crate::achievements::steam::{
    fetch_app_name_by_appid, is_valid_game_name, normalize_steam_icon_url,
};
use crate::AppState;
use notify::{recommended_watcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;
use tauri::Emitter;
use tauri::Manager;

const SCHEMA_REFRESH_INTERVAL_ITERS: u32 = 10;

#[derive(Serialize, Clone)]
pub struct AchievementNotifPayload {
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub rarity: String,
    pub completionpercentage: Option<f32>,
    pub unlocked: u32,
    pub total: u32,
    #[serde(default)]
    pub test: bool,
    pub is_platinum: bool,
    pub unlocked_time: Option<u64>,
    pub game_id: Option<String>,
    pub ach_key: Option<String>,
    /// True when this notification reports a milestone on a progress-based achievement
    /// (e.g. 25%, 50%, 75%) rather than a full unlock.
    #[serde(default)]
    pub is_progress: bool,
    #[serde(default)]
    pub progress_current: Option<f64>,
    #[serde(default)]
    pub progress_max: Option<f64>,
    #[serde(default)]
    pub progress_milestone: Option<u32>,
}

/// Returns a milestone bucket (`25`, `50`, or `75`) once `current / max` crosses
/// the corresponding percentage threshold, or `0` otherwise.
fn progress_milestone_bucket(current: f64, max: f64) -> u32 {
    if !(current.is_finite() && max.is_finite() && max > 1.0 && current > 0.0 && current < max) {
        return 0;
    }
    let ratio = current / max;
    if ratio >= 0.75 {
        75
    } else if ratio >= 0.50 {
        50
    } else if ratio >= 0.25 {
        25
    } else {
        0
    }
}

fn seed_progress_buckets(achievements: &[Achievement]) -> HashMap<String, u32> {
    achievements
        .iter()
        .filter_map(|a| {
            let cur = a.progress?;
            let max = a.max_progress?;
            Some((
                a.key.trim().to_lowercase(),
                progress_milestone_bucket(cur, max),
            ))
        })
        .collect()
}

#[derive(Serialize, Clone)]
pub struct AchievementsUpdatedPayload {
    pub game_id: String,
    pub achievements: Vec<Achievement>,
    pub achievements_total: u32,
}

fn live_keys(achievements: &[Achievement]) -> HashSet<String> {
    achievements
        .iter()
        .map(|achievement| achievement.key.trim().to_lowercase())
        .collect()
}

fn merge_live_achievements(
    schema: &[Achievement],
    live: &[Achievement],
    previous_live_keys: &HashSet<String>,
    current_live_keys: &HashSet<String>,
) -> Vec<Achievement> {
    let live_map: HashMap<String, &Achievement> = live
        .iter()
        .map(|a| (a.key.trim().to_lowercase(), a))
        .collect();
    let mut seen_schema_keys: HashSet<String> = HashSet::new();

    let mut merged: Vec<Achievement> = schema
        .iter()
        .cloned()
        .map(|mut s| {
            let key = s.key.trim().to_lowercase();
            seen_schema_keys.insert(key.clone());

            if !s.icon.is_empty() {
                s.icon = normalize_steam_icon_url(&s.icon);
            }
            if !s.icon_gray.is_empty() {
                s.icon_gray = normalize_steam_icon_url(&s.icon_gray);
            }

            if let Some(live_ach) = live_map.get(&key) {
                s.unlocked = live_ach.unlocked;
                s.progress = live_ach.progress;
                s.max_progress = live_ach.max_progress;
                if live_ach.unlocked {
                    if let Some(t) = live_ach.unlocked_time {
                        if t > 0 {
                            s.unlocked_time = Some(t);
                        } else if s.unlocked_time.is_none() {
                            s.unlocked_time = Some(0);
                        }
                    } else if s.unlocked_time.is_none() {
                        s.unlocked_time = Some(0);
                    }
                } else {
                    s.unlocked_time = None;
                }

                if s.name.is_empty() && !live_ach.name.is_empty() {
                    s.name = live_ach.name.clone();
                }
                if s.desc.is_empty() && !live_ach.desc.is_empty() {
                    s.desc = live_ach.desc.clone();
                }
                if s.icon.is_empty() && !live_ach.icon.is_empty() {
                    s.icon = normalize_steam_icon_url(&live_ach.icon);
                }
                if s.icon_gray.is_empty() && !live_ach.icon_gray.is_empty() {
                    s.icon_gray = normalize_steam_icon_url(&live_ach.icon_gray);
                }
                if s.groupid == 0 && live_ach.groupid != 0 {
                    s.groupid = live_ach.groupid;
                }
                if live_ach.archived {
                    s.archived = true;
                }
            } else if previous_live_keys.contains(&key) && !current_live_keys.contains(&key) {
                s.unlocked = false;
                s.unlocked_time = None;
            }

            s
        })
        .collect();

    for ach in live {
        let key = ach.key.trim().to_lowercase();
        if !seen_schema_keys.contains(&key) {
            let mut cloned = ach.clone();
            if !cloned.icon.is_empty() {
                cloned.icon = normalize_steam_icon_url(&cloned.icon);
            }
            if !cloned.icon_gray.is_empty() {
                cloned.icon_gray = normalize_steam_icon_url(&cloned.icon_gray);
            }
            merged.push(cloned);
        }
    }

    merged
}

fn is_technical_name(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "codex"
            | "empress"
            | "rune"
            | "goldberg"
            | "onlinefix"
            | "tenoke"
            | "flt"
            | "ali213"
            | "valve"
            | "smartsteamemu"
            | "creamapi"
            | "steam_settings"
            | "achievements"
            | "remote"
            | "stats"
    )
}

fn fallback_game_name_from_path(game: &Game) -> Option<String> {
    let path_str = game.path_buf.as_ref()?;
    let mut cursor = Path::new(path_str);
    for _ in 0..6 {
        let Some(parent) = cursor.parent() else { break };
        if let Some(segment) = parent.file_name().and_then(|value| value.to_str()) {
            let candidate = segment.trim();
            if !candidate.is_empty()
                && candidate.parse::<u32>().is_err()
                && !is_technical_name(candidate)
            {
                return Some(candidate.to_string());
            }
        }
        cursor = parent;
    }

    None
}

fn display_game_name(
    game: &Game,
    name_cache: &mut HashMap<String, String>,
    api_lookup_attempted: &mut HashSet<u32>,
    language: &str,
    app_handle: &tauri::AppHandle,
) -> String {
    let direct_name = game.name.trim();
    if is_valid_game_name(direct_name) && !is_technical_name(direct_name) {
        return direct_name.to_string();
    }

    if let Some(cached) = name_cache.get(&game.id) {
        if is_valid_game_name(cached) {
            return cached.clone();
        }
    }

    if let Some(steam_id) = game.steam_id {
        if steam_id > 0 {
            if let Some(disk_name) = crate::lookup_cached_game_name(app_handle, steam_id) {
                name_cache.insert(game.id.clone(), disk_name.clone());
                return disk_name;
            }
        }

        if steam_id > 0 && api_lookup_attempted.insert(steam_id) {
            let api_res =
                tauri::async_runtime::block_on(fetch_app_name_by_appid(steam_id, language));
            if let Ok(Some(api_name)) = api_res {
                if is_valid_game_name(&api_name) && !is_technical_name(&api_name) {
                    crate::cache_resolved_game_name(app_handle, steam_id, &api_name);
                    name_cache.insert(game.id.clone(), api_name.clone());
                    return api_name;
                }
            }

            // Plan B: fallback to SteamGridDB if configured
            let sgdb_key = app_handle
                .state::<AppState>()
                .sgdb_api_key
                .lock()
                .map(|k| k.clone())
                .unwrap_or_default();
            if !sgdb_key.trim().is_empty() {
                let sgdb_res = tauri::async_runtime::block_on(async {
                    let client = reqwest::Client::builder()
                        .timeout(std::time::Duration::from_secs(10))
                        .build()
                        .ok()?;
                    crate::fetch_sgdb_game_name(&client, steam_id, &sgdb_key).await
                });
                if let Some(sgdb_name) = sgdb_res {
                    if is_valid_game_name(&sgdb_name) && !is_technical_name(&sgdb_name) {
                        crate::cache_resolved_game_name(app_handle, steam_id, &sgdb_name);
                        name_cache.insert(game.id.clone(), sgdb_name.clone());
                        return sgdb_name;
                    }
                }
            }
        }
    }

    if let Some(path_name) = fallback_game_name_from_path(game) {
        name_cache.insert(game.id.clone(), path_name.clone());
        return path_name;
    }

    let unknown = match language {
        "fr" => "Jeu inconnu",
        "en" => "Unknown Game",
        "es" => "Juego desconocido",
        "de" => "Unbekanntes Spiel",
        "it" => "Gioco sconosciuto",
        _ => "Unknown Game",
    };

    if let Some(sid) = game.steam_id {
        format!("{} (AppID {})", unknown, sid)
    } else {
        format!("{} (ID {})", unknown, game.id)
    }
}

fn rarity_label(percentage: Option<f32>, language: &str) -> String {
    match language {
        "fr" => match percentage {
            Some(p) if p <= 0.1 => "Mythique".to_string(),
            Some(p) if p <= 1.0 => "Légendaire".to_string(),
            Some(p) if p <= 3.0 => "Épique".to_string(),
            Some(p) if p <= 7.0 => "Très rare".to_string(),
            Some(p) if p <= 15.0 => "Rare".to_string(),
            Some(p) if p <= 35.0 => "Peu commun".to_string(),
            Some(_) => "Commun".to_string(),
            None => String::new(),
        },
        "en" => match percentage {
            Some(p) if p <= 0.1 => "Mythic".to_string(),
            Some(p) if p <= 1.0 => "Legendary".to_string(),
            Some(p) if p <= 3.0 => "Epic".to_string(),
            Some(p) if p <= 7.0 => "Very Rare".to_string(),
            Some(p) if p <= 15.0 => "Rare".to_string(),
            Some(p) if p <= 35.0 => "Uncommon".to_string(),
            Some(_) => "Common".to_string(),
            None => String::new(),
        },
        "es" => match percentage {
            Some(p) if p <= 0.1 => "Mítico".to_string(),
            Some(p) if p <= 1.0 => "Legendario".to_string(),
            Some(p) if p <= 3.0 => "Épico".to_string(),
            Some(p) if p <= 7.0 => "Muy raro".to_string(),
            Some(p) if p <= 15.0 => "Raro".to_string(),
            Some(p) if p <= 35.0 => "Poco común".to_string(),
            Some(_) => "Común".to_string(),
            None => String::new(),
        },
        "de" => match percentage {
            Some(p) if p <= 0.1 => "Mythisch".to_string(),
            Some(p) if p <= 1.0 => "Legendär".to_string(),
            Some(p) if p <= 3.0 => "Episch".to_string(),
            Some(p) if p <= 7.0 => "Sehr selten".to_string(),
            Some(p) if p <= 15.0 => "Selten".to_string(),
            Some(p) if p <= 35.0 => "Ungewöhnlich".to_string(),
            Some(_) => "Häufig".to_string(),
            None => String::new(),
        },
        "it" => match percentage {
            Some(p) if p <= 0.1 => "Mitico".to_string(),
            Some(p) if p <= 1.0 => "Leggendario".to_string(),
            Some(p) if p <= 3.0 => "Epico".to_string(),
            Some(p) if p <= 7.0 => "Molto raro".to_string(),
            Some(p) if p <= 15.0 => "Raro".to_string(),
            Some(p) if p <= 35.0 => "Non comune".to_string(),
            Some(_) => "Comune".to_string(),
            None => String::new(),
        },
        _ => match percentage {
            Some(p) if p <= 0.1 => "Mythic".to_string(),
            Some(p) if p <= 1.0 => "Legendary".to_string(),
            Some(p) if p <= 3.0 => "Epic".to_string(),
            Some(p) if p <= 7.0 => "Very Rare".to_string(),
            Some(p) if p <= 15.0 => "Rare".to_string(),
            Some(p) if p <= 35.0 => "Uncommon".to_string(),
            Some(_) => "Common".to_string(),
            None => String::new(),
        },
    }
}

pub fn start(app_handle: tauri::AppHandle) {
    let (tx, rx) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        let mut watcher = recommended_watcher(tx).unwrap();

        let parsers = crate::emulators::default_parsers();

        let mut watch_paths = HashSet::new();
        for parser in &parsers {
            for loc in parser.known_locations() {
                if loc.exists() {
                    watch_paths.insert(loc);
                }
            }
        }

        for path in watch_paths {
            let _ = watcher.watch(&path, RecursiveMode::Recursive);
        }

        let mut unlocked_by_game: HashMap<String, HashSet<String>> = HashMap::new();
        let mut live_keys_by_game: HashMap<String, HashSet<String>> = HashMap::new();
        let mut progress_bucket_by_game: HashMap<String, HashMap<String, u32>> = HashMap::new();
        let mut iter_count_by_game: HashMap<String, u32> = HashMap::new();
        let mut game_name_cache: HashMap<String, String> = HashMap::new();
        let mut api_lookup_attempted: HashSet<u32> = HashSet::new();

        // Initialize state from AppState if any
        {
            if let Ok(games) = app_handle.state::<AppState>().games.lock() {
                for game in games.iter() {
                    let unlocked = game
                        .achievements
                        .iter()
                        .filter(|a| a.unlocked || a.unlocked_time.is_some())
                        .map(|a| a.key.trim().to_lowercase())
                        .collect();
                    unlocked_by_game.insert(game.id.clone(), unlocked);
                    live_keys_by_game.insert(game.id.clone(), live_keys(&game.achievements));
                    progress_bucket_by_game
                        .insert(game.id.clone(), seed_progress_buckets(&game.achievements));
                }
            }
        }

        let _ = app_handle.emit("watcher-status", true);

        while let Ok(Ok(first_event)) = rx.recv() {
            let mut paths_changed = HashSet::new();
            for p in first_event.paths {
                paths_changed.insert(p);
            }

            std::thread::sleep(Duration::from_millis(200));

            while let Ok(Ok(evt)) = rx.try_recv() {
                for p in evt.paths {
                    paths_changed.insert(p);
                }
            }

            let games = {
                let state = app_handle.state::<AppState>();
                state.games.lock().map(|g| g.clone()).unwrap_or_default()
            };

            for game in &games {
                let Some(ref path_buf) = game.path_buf else {
                    continue;
                };
                let game_path = std::path::Path::new(path_buf);

                // Normalize a path for robust case-insensitive comparison on Windows:
                // strip UNC prefix (\\?\), lowercase, unify separators.
                let normalize_path = |p: &std::path::Path| -> String {
                    let s = p.to_string_lossy();
                    s.trim_start_matches(r"\\?\")
                        .to_lowercase()
                        .replace('/', "\\")
                };

                let norm_game = normalize_path(game_path);
                // Also precompute the parent directory of the game path (for file-based paths like achievements.json)
                let norm_game_parent = game_path.parent().map(normalize_path).unwrap_or_default();

                let path_matches = !path_buf.is_empty()
                    && paths_changed.iter().any(|p| {
                        let norm_p = normalize_path(p);
                        // Match if:
                        // 1. The changed path IS exactly the game file (e.g. achievements.json)
                        // 2. The changed path is inside the game directory (when path_buf is a dir)
                        // 3. The changed path is the parent dir of the game file (notify sometimes emits the folder)
                        // 4. The changed path is a sibling file inside the game file's parent dir
                        norm_p == norm_game
                            || norm_p.starts_with(&format!("{}\\", norm_game))
                            || (!norm_game_parent.is_empty()
                                && (norm_p == norm_game_parent
                                    || norm_p.starts_with(&format!("{}\\", norm_game_parent))))
                    });

                if path_matches {
                    let achievements = match_emulator(game.clone());
                    let current_live_keys = live_keys(&achievements);

                    // Snapshot the baseline BEFORE the merge so we can diff against it.
                    // Seed unlocked_by_game / live_keys_by_game from AppState if not yet seen.
                    if !unlocked_by_game.contains_key(&game.id)
                        || !live_keys_by_game.contains_key(&game.id)
                        || !progress_bucket_by_game.contains_key(&game.id)
                    {
                        let stored_achs: Option<Vec<Achievement>> = {
                            let state = app_handle.state::<AppState>();
                            state.games.lock().ok().and_then(|gs| {
                                gs.iter()
                                    .find(|g| g.id == game.id)
                                    .map(|g| g.achievements.clone())
                            })
                        };
                        if let Some(ref achs) = stored_achs {
                            if !unlocked_by_game.contains_key(&game.id) {
                                let baseline: HashSet<String> = achs
                                    .iter()
                                    .filter(|a| a.unlocked || a.unlocked_time.is_some())
                                    .map(|a| a.key.trim().to_lowercase())
                                    .collect();
                                unlocked_by_game.insert(game.id.clone(), baseline);
                            }
                            if !live_keys_by_game.contains_key(&game.id) {
                                live_keys_by_game.insert(game.id.clone(), live_keys(achs));
                            }
                            if !progress_bucket_by_game.contains_key(&game.id) {
                                progress_bucket_by_game
                                    .insert(game.id.clone(), seed_progress_buckets(achs));
                            }
                        }
                    }

                    // Snapshot previous state before updating AppState.
                    let snapshot_previous_unlocked: HashSet<String> =
                        unlocked_by_game.get(&game.id).cloned().unwrap_or_default();
                    let snapshot_previous_live_keys: HashSet<String> =
                        live_keys_by_game.get(&game.id).cloned().unwrap_or_default();
                    let mut game_progress_buckets: HashMap<String, u32> = progress_bucket_by_game
                        .get(&game.id)
                        .cloned()
                        .unwrap_or_default();

                    let iter_count = {
                        let entry = iter_count_by_game.entry(game.id.clone()).or_insert(0);
                        *entry = entry.wrapping_add(1);
                        *entry
                    };

                    let mut schema_refreshed = false;

                    // Refresh Steam achievement schema/icons when:
                    // 1. New achievement keys are added to the game (e.g. a new DLC is added, even if locked),
                    // 2. Any achievement is missing its icon, OR
                    // 3. Every `SCHEMA_REFRESH_INTERVAL_ITERS` watcher iterations.
                    if let Some(steam_id) = game.steam_id.filter(|&id| id > 0) {
                        let stored_schema_snapshot: Vec<Achievement> = {
                            let state = app_handle.state::<AppState>();
                            state
                                .games
                                .lock()
                                .ok()
                                .and_then(|gs| {
                                    gs.iter()
                                        .find(|g| g.id == game.id)
                                        .map(|g| g.achievements.clone())
                                })
                                .unwrap_or_else(|| game.achievements.clone())
                        };

                        let has_new_live_keys = current_live_keys
                            .iter()
                            .any(|k| !snapshot_previous_live_keys.contains(k));
                        let needs_schema_refresh = crate::needs_achievement_schema_refresh(
                            &stored_schema_snapshot,
                            &achievements,
                        );
                        let periodic_refresh = iter_count % SCHEMA_REFRESH_INTERVAL_ITERS == 0;

                        if has_new_live_keys || needs_schema_refresh || periodic_refresh {
                            log::info!(
                                "[watcher] Refreshing achievement schema/icons for game '{}' (AppID {}, new_keys={}, missing_icons={}, periodic={})",
                                game.id,
                                steam_id,
                                has_new_live_keys,
                                needs_schema_refresh,
                                periodic_refresh
                            );
                            let (refreshed_schema, refreshed_groups) =
                                tauri::async_runtime::block_on(
                                    crate::refresh_game_achievements_schema(&app_handle, steam_id),
                                );
                            if !refreshed_schema.is_empty() {
                                schema_refreshed = true;
                                let state = app_handle.state::<AppState>();
                                if let Ok(mut gs) = state.games.lock() {
                                    if let Some(stored) = gs.iter_mut().find(|g| g.id == game.id) {
                                        stored.achievements = crate::merge_schema_with_local(
                                            refreshed_schema,
                                            &stored.achievements,
                                        );
                                        stored.achievements_total =
                                            stored.achievements.len() as u32;
                                        if !refreshed_groups.is_empty() {
                                            stored.achievement_groups = refreshed_groups;
                                        } else if stored.achievement_groups.is_empty() {
                                            stored.achievement_groups =
                                                crate::achievements::stats_schema::schema_groups_for_app(steam_id);
                                        }
                                    }
                                };
                            }
                        }
                    }

                    let user_data = crate::user_data::load_user_data(&app_handle);
                    let (ui_achievements, ui_total, ui_groups) = {
                        let state = app_handle.state::<AppState>();
                        state
                            .games
                            .lock()
                            .ok()
                            .and_then(|mut gs| {
                                gs.iter_mut().find(|g| g.id == game.id).map(|stored| {
                                    let mut merged = merge_live_achievements(
                                        &stored.achievements,
                                        &achievements,
                                        &snapshot_previous_live_keys,
                                        &current_live_keys,
                                    );
                                    crate::commands::apply_manual_overrides_to_list(
                                        &game.id,
                                        &mut merged,
                                        &user_data,
                                    );
                                    let total = merged.len() as u32;
                                    stored.achievements = merged.clone();
                                    stored.achievements_total = total;
                                    if stored.achievement_groups.is_empty() {
                                        if let Some(sid) = stored.steam_id.filter(|&id| id > 0) {
                                            stored.achievement_groups =
                                                crate::achievements::stats_schema::schema_groups_for_app(sid);
                                        }
                                    }
                                    (merged, total, stored.achievement_groups.clone())
                                })
                            })
                            .unwrap_or_else(|| {
                                let mut fallback = achievements.clone();
                                crate::commands::apply_manual_overrides_to_list(
                                    &game.id,
                                    &mut fallback,
                                    &user_data,
                                );
                                let total = fallback.len() as u32;
                                (fallback, total, game.achievement_groups.clone())
                            })
                    };

                    let mut true_current_unlocked = HashSet::new();
                    for a in &ui_achievements {
                        if a.unlocked || a.unlocked_time.is_some() {
                            true_current_unlocked.insert(a.key.trim().to_lowercase());
                        }
                    }

                    let previous_unlocked = &snapshot_previous_unlocked;

                    let newly_unlocked: Vec<Achievement> = ui_achievements
                        .iter()
                        .filter(|a| {
                            let key = a.key.trim().to_lowercase();
                            true_current_unlocked.contains(&key)
                                && !previous_unlocked.contains(&key)
                        })
                        .cloned()
                        .collect();

                    let excluded_group_ids: HashSet<u32> = ui_groups
                        .iter()
                        .filter(|g| g.developeronly || !g.ispublic)
                        .map(|g| g.groupid)
                        .collect();
                    let archived_group_ids: HashSet<u32> = ui_groups
                        .iter()
                        .filter(|g| g.archived)
                        .map(|g| g.groupid)
                        .collect();
                    let completion = crate::achievements::models::compute_game_completion(
                        &ui_achievements,
                        &ui_groups,
                    );
                    let total = if completion.total_all > 0 {
                        completion.total_all
                    } else {
                        ui_total
                    };
                    let unlocked_count_total = if completion.total_all > 0 {
                        completion.unlocked_all
                    } else {
                        true_current_unlocked.len() as u32
                    };
                    let visible_newly_unlocked: Vec<Achievement> = newly_unlocked
                        .into_iter()
                        .filter(|a| a.groupid == 0 || !excluded_group_ids.contains(&a.groupid))
                        .collect();

                    if !visible_newly_unlocked.is_empty() {
                        let prev_achievements: Vec<Achievement> = ui_achievements
                            .iter()
                            .map(|a| {
                                let key = a.key.trim().to_lowercase();
                                let mut cloned = a.clone();
                                cloned.unlocked = snapshot_previous_unlocked.contains(&key);
                                cloned
                            })
                            .collect();
                        let was_platinum = crate::achievements::models::compute_game_completion(
                            &prev_achievements,
                            &ui_groups,
                        )
                        .is_platinum;
                        let is_game_completed = completion.is_platinum && !was_platinum;

                        let language = {
                            let state = app_handle.state::<AppState>();
                            state
                                .language
                                .lock()
                                .map(|l| l.clone())
                                .unwrap_or_else(|_| "fr".to_string())
                        };

                        let display_name = display_game_name(
                            game,
                            &mut game_name_cache,
                            &mut api_lookup_attempted,
                            &language,
                            &app_handle,
                        );
                        let enriched_game_achievements: Vec<Achievement> = ui_achievements.clone();

                        let num_new = visible_newly_unlocked.len();
                        let base_unlocked = unlocked_count_total.saturating_sub(num_new as u32);
                        for (idx, ach) in visible_newly_unlocked.iter().enumerate() {
                            log::info!(
                                "[watcher] Achievement unlocked for '{}' (ID {}): {}",
                                display_name,
                                game.id,
                                ach.key
                            );

                            let enriched = enriched_game_achievements.iter().find(|a| {
                                a.key.trim().to_lowercase() == ach.key.trim().to_lowercase()
                            });

                            let ach_name = enriched
                                .map(|e| e.name.clone())
                                .filter(|n| !n.is_empty())
                                .unwrap_or_else(|| ach.name.clone());

                            let ach_desc = enriched
                                .map(|e| e.desc.clone())
                                .filter(|d| !d.is_empty())
                                .unwrap_or_default();

                            let ach_icon = enriched
                                .map(|e| e.icon.clone())
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| ach.icon.clone());

                            let completion_pct: Option<f32> = enriched
                                .and_then(|e| e.completionpercentage.parse::<f32>().ok())
                                .filter(|&p| p > 0.0);

                            let rarity = rarity_label(completion_pct, &language);

                            // Only the very last achievement in the batch gets the platinum flag if the game is now 100%
                            let is_platinum = is_game_completed && (idx == num_new - 1);

                            // We need to calculate the intermediate unlocked count for the UI ring
                            // If we unlock 3 at once and end at 50/50, the first should show 48/50, second 49/50, third 50/50
                            let current_unlocked_display =
                                (base_unlocked + (idx as u32) + 1).min(total);
                            let (notif_unlocked, notif_total) = if is_platinum {
                                (completion.unlocked_base, completion.total_base)
                            } else {
                                (current_unlocked_display, total)
                            };

                            let payload = AchievementNotifPayload {
                                name: ach_name,
                                desc: ach_desc,
                                icon: if ach_icon.is_empty() {
                                    None
                                } else {
                                    Some(ach_icon)
                                },
                                rarity,
                                completionpercentage: completion_pct,
                                unlocked: notif_unlocked,
                                total: notif_total,
                                test: false,
                                is_platinum,
                                unlocked_time: ach.unlocked_time,
                                game_id: Some(game.id.clone()),
                                ach_key: Some(ach.key.clone()),
                                is_progress: false,
                                progress_current: None,
                                progress_max: None,
                                progress_milestone: None,
                            };

                            crate::overlay::raise(&app_handle);
                            let _ = app_handle.emit_to(
                                crate::overlay::OVERLAY_LABEL,
                                "achievement-notif",
                                &payload,
                            );
                            // Only flush once per unlock batch so simultaneous unlocks share one clip
                            if idx == num_new - 1 {
                                crate::replay::schedule_flush(
                                    app_handle.clone(),
                                    game.id.clone(),
                                    ach.key.clone(),
                                );
                            }
                        }
                    }

                    // Check for milestone crossings on still-locked progress achievements.
                    let language = {
                        let state = app_handle.state::<AppState>();
                        state
                            .language
                            .lock()
                            .map(|l| l.clone())
                            .unwrap_or_else(|_| "fr".to_string())
                    };
                    let mut progress_changed = false;
                    for ach in &ui_achievements {
                        if ach.groupid != 0 && excluded_group_ids.contains(&ach.groupid) {
                            continue;
                        }
                        if ach.archived || archived_group_ids.contains(&ach.groupid) {
                            continue;
                        }
                        let key = ach.key.trim().to_lowercase();
                        if true_current_unlocked.contains(&key) {
                            continue;
                        }
                        let (Some(cur), Some(max)) = (ach.progress, ach.max_progress) else {
                            continue;
                        };
                        let new_bucket = progress_milestone_bucket(cur, max);
                        let prev_bucket = game_progress_buckets.get(&key).copied().unwrap_or(0);
                        if new_bucket > prev_bucket {
                            progress_changed = true;
                            game_progress_buckets.insert(key.clone(), new_bucket);
                            let completion_pct: Option<f32> = ach
                                .completionpercentage
                                .parse::<f32>()
                                .ok()
                                .filter(|&p| p > 0.0);
                            let icon = if !ach.icon_gray.is_empty() {
                                Some(ach.icon_gray.clone())
                            } else if !ach.icon.is_empty() {
                                Some(ach.icon.clone())
                            } else {
                                None
                            };
                            let payload = AchievementNotifPayload {
                                name: if ach.name.is_empty() {
                                    ach.key.clone()
                                } else {
                                    ach.name.clone()
                                },
                                desc: ach.desc.clone(),
                                icon,
                                rarity: rarity_label(completion_pct, &language),
                                completionpercentage: completion_pct,
                                unlocked: unlocked_count_total,
                                total,
                                test: false,
                                is_platinum: false,
                                unlocked_time: None,
                                game_id: Some(game.id.clone()),
                                ach_key: Some(ach.key.clone()),
                                is_progress: true,
                                progress_current: Some(cur),
                                progress_max: Some(max),
                                progress_milestone: Some(new_bucket),
                            };
                            crate::overlay::raise(&app_handle);
                            let _ = app_handle.emit_to(
                                crate::overlay::OVERLAY_LABEL,
                                "achievement-progress-notif",
                                &payload,
                            );
                        }
                    }

                    let meaningful_update = schema_refreshed
                        || true_current_unlocked != snapshot_previous_unlocked
                        || current_live_keys != snapshot_previous_live_keys
                        || progress_changed;

                    unlocked_by_game.insert(game.id.clone(), true_current_unlocked);
                    live_keys_by_game.insert(game.id.clone(), current_live_keys);
                    progress_bucket_by_game.insert(game.id.clone(), game_progress_buckets);

                    if meaningful_update {
                        if let Ok(gs) = app_handle.state::<AppState>().games.lock() {
                            crate::save_games_cache_async(&app_handle, gs.clone());
                        }
                    }

                    let updated_payload = AchievementsUpdatedPayload {
                        game_id: game.id.clone(),
                        achievements: ui_achievements,
                        achievements_total: ui_total,
                    };
                    let _ = app_handle.emit("achievements-updated", &updated_payload);
                }
            }
        }
    });
}

fn current_language(app_handle: &tauri::AppHandle) -> String {
    let state = app_handle.state::<AppState>();
    state
        .language
        .lock()
        .map(|l| l.clone())
        .unwrap_or_else(|_| "fr".to_string())
}

pub fn emit_test_notification(app_handle: &tauri::AppHandle) {
    let language = current_language(app_handle);

    let payload = AchievementNotifPayload {
        name: "Test Achievement".to_string(),
        desc: "This is a test notification".to_string(),
        icon: None,
        rarity: rarity_label(Some(2.5), &language),
        completionpercentage: Some(2.5),
        unlocked: 5,
        total: 50,
        test: true,
        is_platinum: false,
        unlocked_time: Some(1714470000),
        game_id: None,
        ach_key: None,
        is_progress: false,
        progress_current: None,
        progress_max: None,
        progress_milestone: None,
    };

    crate::overlay::raise(app_handle);
    let _ = app_handle.emit_to(crate::overlay::OVERLAY_LABEL, "achievement-notif", &payload);
}

pub fn emit_test_progress_notification(app_handle: &tauri::AppHandle) {
    let language = current_language(app_handle);
    let (name, desc) = match language.as_str() {
        "en" => ("Test Progress (50%)", "50% progress milestone reached"),
        "es" => ("Progreso de prueba (50%)", "Hito de progreso del 50 % alcanzado"),
        "de" => ("Test-Fortschritt (50%)", "50-%-Fortschrittsmeilenstein erreicht"),
        "it" => ("Progresso test (50%)", "Traguardo di progresso 50% raggiunto"),
        _ => ("Test Progression (50%)", "Palier de progression 50 % atteint"),
    };

    let payload = AchievementNotifPayload {
        name: name.to_string(),
        desc: desc.to_string(),
        icon: None,
        rarity: rarity_label(None, &language),
        completionpercentage: None,
        unlocked: 5,
        total: 50,
        test: true,
        is_platinum: false,
        unlocked_time: None,
        game_id: None,
        ach_key: None,
        is_progress: true,
        progress_current: Some(50.0),
        progress_max: Some(100.0),
        progress_milestone: Some(50),
    };

    crate::overlay::raise(app_handle);
    let _ = app_handle.emit_to(
        crate::overlay::OVERLAY_LABEL,
        "achievement-progress-notif",
        &payload,
    );
}

#[cfg(test)]
mod tests {
    use super::progress_milestone_bucket;

    #[test]
    fn returns_zero_when_max_is_one_or_less() {
        assert_eq!(progress_milestone_bucket(0.5, 1.0), 0);
        assert_eq!(progress_milestone_bucket(1.0, 1.0), 0);
        assert_eq!(progress_milestone_bucket(0.5, 0.5), 0);
        assert_eq!(progress_milestone_bucket(0.0, 0.0), 0);
        assert_eq!(progress_milestone_bucket(5.0, -10.0), 0);
    }

    #[test]
    fn returns_zero_below_twenty_five_percent_and_non_positive() {
        assert_eq!(progress_milestone_bucket(0.0, 100.0), 0);
        assert_eq!(progress_milestone_bucket(-5.0, 100.0), 0);
        assert_eq!(progress_milestone_bucket(1.0, 5.0), 0);
        assert_eq!(progress_milestone_bucket(24.99, 100.0), 0);
    }

    #[test]
    fn maps_progress_ratios_to_expected_milestone_buckets() {
        assert_eq!(progress_milestone_bucket(25.0, 100.0), 25);
        assert_eq!(progress_milestone_bucket(1.0, 4.0), 25);
        assert_eq!(progress_milestone_bucket(49.99, 100.0), 25);

        assert_eq!(progress_milestone_bucket(50.0, 100.0), 50);
        assert_eq!(progress_milestone_bucket(2.0, 4.0), 50);
        assert_eq!(progress_milestone_bucket(74.99, 100.0), 50);

        assert_eq!(progress_milestone_bucket(75.0, 100.0), 75);
        assert_eq!(progress_milestone_bucket(3.0, 4.0), 75);
        assert_eq!(progress_milestone_bucket(99.99, 100.0), 75);
    }

    #[test]
    fn returns_zero_when_complete_or_non_finite() {
        assert_eq!(progress_milestone_bucket(100.0, 100.0), 0);
        assert_eq!(progress_milestone_bucket(120.0, 100.0), 0);
        assert_eq!(progress_milestone_bucket(f64::NAN, 100.0), 0);
        assert_eq!(progress_milestone_bucket(50.0, f64::NAN), 0);
        assert_eq!(progress_milestone_bucket(f64::INFINITY, 100.0), 0);
        assert_eq!(progress_milestone_bucket(50.0, f64::INFINITY), 0);
        assert_eq!(progress_milestone_bucket(f64::NEG_INFINITY, 100.0), 0);
    }
}
