// src/lib/stores/Games.ts
import { writable, derived, get } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { settings } from './settings.js';
import { isSyncing } from './ui.js';
import {
	ACHIEVEMENT_TAG_KEYS,
	normalizeAchievementTagKey,
	normalizeAchievementTags,
	computeRemainingCompletionistHours,
	formatRemainingTimeHours,
	RARITY_TIERS_7,
	getRarityTier7,
	getRarityTierIndex,
	getRarityCssVar,
	type AchievementTagKey,
	type RarityTier7
} from '../utils/achievementHelpers.js';
import { computeGameProgress, filterPublicGroups } from '../utils/progressionMetrics.js';

export {
	ACHIEVEMENT_TAG_KEYS,
	normalizeAchievementTagKey,
	normalizeAchievementTags,
	computeRemainingCompletionistHours,
	formatRemainingTimeHours,
	RARITY_TIERS_7,
	getRarityTier7,
	getRarityTierIndex,
	getRarityCssVar,
	computeGameProgress,
	filterPublicGroups,
	type AchievementTagKey,
	type RarityTier7
};

export interface Achievement {
	key: string;
	name: string;
	unlocked: boolean;
	icon: string;
	icon_gray: string;
	unlocked_time: number | null;
	rarity: string;
	completionpercentage: string;
	desc: string;
	hidden?: boolean;
	/** Current value of a progress-based achievement (null when not progress-based). */
	progress?: number | null;
	/** Target value of a progress-based achievement (always > 0 when set). */
	max_progress?: number | null;
	groupid?: number;
	archived?: boolean;
	/** Optional user-written personal note displayed on the sheet and HUD. */
	note?: string | null;
	/** Canonical marker tags assigned by the user (`missable`, `multi`, `ngplus`, `buggy`). */
	tags?: string[];
}

export interface AchievementGroup {
	groupid: number;
	localized_name: string;
	dlcappid: number;
	archived: boolean;
	developeronly: boolean;
	ispublic: boolean;
	order: number;
}

export interface AchievementSetSection {
	id: string;
	groupid: number;
	title: string;
	isDlc: boolean;
	dlcappid: number;
	archived: boolean;
	unlocked: number;
	total: number;
	pct: number;
	achievements: Achievement[];
}

export interface GameProgressSummary {
	unlockedBase: number;
	totalBase: number;
	platinumPct: number;
	isPlatinum: boolean;
	unlockedAll: number;
	totalAll: number;
	globalPct: number;
	hasDlc: boolean;
	sections: AchievementSetSection[];
}

export type SourceType =
	| { type: 'Emulator'; value: string }
	| { type: 'RetroAchievements' }
	| { type: 'Custom' };

export interface Game {
	name: string;
	id: string;
	steam_id: number | null;
	game_icon: string;
	steamgrid_icon_url: string;
	header_image_url: string;
	background_image_url: string;
	achievements_total: number;
	achievements: Achievement[];
	achievement_groups?: AchievementGroup[];
	path_buf: string | null;
	source: SourceType;
	genres: string[];
	is_favorite: boolean;
	tags: string[];
	playtime_seconds?: number;
}

export interface OwnedGame {
	appid: number;
	name?: string;
	img_icon_url?: string;
	playtime_forever?: number;
}

export interface HltbData {
	game_id: string;
	title: string;
	main_hours: number | null;
	main_extra_hours: number | null;
	completionist_hours: number | null;
	source: string;
	fetched_at: number;
}

type AchievementsUpdatedPayload = {
	game_id?: string;
	achievements?: Achievement[];
	achievements_total?: number;
};

type PlaytimeUpdatedPayload = {
	game_id: string;
	playtime_seconds: number;
};

export type RarityTier = 'legendary' | 'epic' | 'rare' | 'common';

export interface RarityPalette {
	tier: RarityTier;
	color: string;
	bg: string;
	border: string;
	glow: string;
}

const RARITY_PALETTES: Record<RarityTier, RarityPalette> = {
	legendary: {
		tier: 'legendary',
		color: '#f5b841',
		bg: 'rgba(245, 184, 65, 0.14)',
		border: 'rgba(245, 184, 65, 0.38)',
		glow: 'none'
	},
	epic: {
		tier: 'epic',
		color: '#b57cff',
		bg: 'rgba(181, 124, 255, 0.14)',
		border: 'rgba(181, 124, 255, 0.36)',
		glow: 'none'
	},
	rare: {
		tier: 'rare',
		color: '#4ea8de',
		bg: 'rgba(78, 168, 222, 0.14)',
		border: 'rgba(78, 168, 222, 0.34)',
		glow: 'none'
	},
	common: {
		tier: 'common',
		color: '#8b93a6',
		bg: 'rgba(139, 147, 166, 0.12)',
		border: 'rgba(139, 147, 166, 0.26)',
		glow: 'none'
	}
};

export function getGameHeaderUrl(game: Game): string {
	if (game.header_image_url?.trim()) {
		return game.header_image_url;
	}
	return `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id || game.id}/header.jpg`;
}

export function getGameIconUrl(game: Game): string {
	if (game.steamgrid_icon_url?.trim()) {
		return game.steamgrid_icon_url;
	}
	if (game.game_icon?.trim()) {
		if (
			game.game_icon.startsWith('http') ||
			game.game_icon.startsWith('data:') ||
			game.game_icon.startsWith('asset:') ||
			game.game_icon.startsWith('/')
		) {
			return game.game_icon;
		}
		if (!game.game_icon.includes('/') && !game.game_icon.includes('\\') && game.steam_id) {
			return `https://media.steampowered.com/steamcommunity/public/images/apps/${game.steam_id}/${game.game_icon}.ico`;
		}
	}
	return getGameHeaderUrl(game);
}

export function getGameCompletionPct(game: Game): number {
	const achs = game.achievements ?? [];
	if (achs.length === 0) return 0;
	const progress = computeGameProgress(achs, game.achievement_groups);
	if (progress.isPlatinum) return 100;
	return Math.min(99, Math.max(0, Math.round(progress.platinumPct)));
}

export function getRarityTier(percent?: number | string): RarityTier {
	if (percent === undefined || percent === null || percent === '') return 'common';
	const val = typeof percent === 'number' ? percent : parseFloat(percent);
	if (!Number.isFinite(val)) return 'common';
	if (val < 5) return 'legendary';
	if (val < 15) return 'epic';
	if (val < 40) return 'rare';
	return 'common';
}

export function getRarityPalette(percent?: number | string): RarityPalette {
	return RARITY_PALETTES[getRarityTier(percent)];
}

export function formatPlaytime(seconds?: number): string {
	const s = Math.max(0, Math.floor(seconds || 0));
	if (s === 0) return '0m';
	if (s < 60) return '< 1m';
	const hours = Math.floor(s / 3600);
	const mins = Math.floor((s % 3600) / 60);
	if (hours === 0) return `${mins}m`;
	if (mins === 0) return `${hours}h`;
	return `${hours}h ${mins}m`;
}

/**
 * Computes the Gamerscore (XP) value of a single achievement based on its global completion rate.
 */
export function getAchievementPoints(ach: Achievement): number {
	const pct = parseFloat(ach.completionpercentage || '');
	if (!Number.isFinite(pct) || pct <= 0) return 15;
	if (pct <= 0.1) return 200;
	if (pct <= 1.0) return 100;
	if (pct <= 3.0) return 60;
	if (pct <= 7.0) return 40;
	if (pct <= 15.0) return 25;
	if (pct <= 35.0) return 15;
	return 10;
}

export interface ProfileRankInfo {
	score: number;
	level: number;
	currentLevelXp: number;
	nextLevelXp: number;
	progressPct: number;
}

export function calculateProfileRank(gamesList: Game[]): ProfileRankInfo {
	let score = 0;
	for (const g of gamesList) {
		const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
		for (const section of progress.sections) {
			for (const a of section.achievements) {
				if (a.unlocked) {
					score += getAchievementPoints(a);
				}
			}
		}
		if (progress.isPlatinum) {
			score += 250; // Platinum / 100% completion bonus
		}
	}

	// Level curve: L = floor(sqrt(score / 100)) + 1
	// Level 1 starts at 0 XP, Level 2 at 100 XP, Level 3 at 400 XP, Level 4 at 900 XP, etc.
	const rawLevel = Math.floor(Math.sqrt(score / 100)) + 1;
	const levelFloorXp = (rawLevel - 1) * (rawLevel - 1) * 100;
	const levelCeilXp = rawLevel * rawLevel * 100;
	const span = Math.max(1, levelCeilXp - levelFloorXp);
	const currentLevelXp = score - levelFloorXp;
	const progressPct = Math.min(100, Math.max(0, Math.round((currentLevelXp / span) * 100)));

	return {
		score,
		level: rawLevel,
		currentLevelXp,
		nextLevelXp: span,
		progressPct
	};
}

export interface GameComputedStats {
	progress: GameProgressSummary;
	completionPct: number;
	isPlatinum: boolean;
	unlockedAll: number;
	totalAll: number;
	unlockedBase: number;
	totalBase: number;
	unlockedDisplay: number;
	totalDisplay: number;
	lastUnlockedTs: number;
	hasAnyUnlock: boolean;
	searchText: string;
}

export interface RecentAchievementEntry {
	ach: Achievement;
	gameId: string;
	gameName: string;
	fallbackIcon: string;
}

export interface LibrarySummary {
	byId: Map<string, Game>;
	bySteamId: Map<number, Game>;
	statsById: Map<string, GameComputedStats>;
	totalUnlockedAchievements: number;
	totalCompletedGames: number;
	totalPossibleAchievements: number;
	totalPlaytimeSeconds: number;
	profileRank: ProfileRankInfo;
	rarityCounts: Record<RarityTier7, number>;
	recentActivity: RecentAchievementEntry[];
	recentlyPlayed: Game[];
}

function getPlatformSearchLabel(game: Game): string {
	if (typeof game.source === 'object' && game.source) {
		if (game.source.type === 'Emulator') {
			return game.source.value || 'PC';
		}
		return game.source.type;
	}
	return 'PC';
}

function isSteamEmulatorGame(game: Game): boolean {
	return (
		typeof game.source === 'object' &&
		game.source?.type === 'Emulator' &&
		game.source.value?.toLowerCase() === 'steam'
	);
}

function buildProfileRankFromScore(score: number): ProfileRankInfo {
	const rawLevel = Math.floor(Math.sqrt(score / 100)) + 1;
	const levelFloorXp = (rawLevel - 1) * (rawLevel - 1) * 100;
	const levelCeilXp = rawLevel * rawLevel * 100;
	const span = Math.max(1, levelCeilXp - levelFloorXp);
	const currentLevelXp = score - levelFloorXp;
	const progressPct = Math.min(100, Math.max(0, Math.round((currentLevelXp / span) * 100)));

	return {
		score,
		level: rawLevel,
		currentLevelXp,
		nextLevelXp: span,
		progressPct
	};
}

function isTauriRuntime(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const RECENT_ACTIVITY_LIMIT = 12;

export const games = writable<Game[]>([]);
let achievementsSyncInitialized = false;
let activeSyncPromise: Promise<void> | null = null;

export const librarySummary = derived(games, ($games): LibrarySummary => {
	const byId = new Map<string, Game>();
	const bySteamId = new Map<number, Game>();
	const statsById = new Map<string, GameComputedStats>();
	const rarityCounts: Record<RarityTier7, number> = {
		mythic: 0,
		legendary: 0,
		epic: 0,
		'very-rare': 0,
		rare: 0,
		uncommon: 0,
		common: 0
	};
	const recentActivity: RecentAchievementEntry[] = [];
	const playedGames: Game[] = [];

	let totalUnlockedAchievements = 0;
	let totalCompletedGames = 0;
	let totalPossibleAchievements = 0;
	let totalPlaytimeSeconds = 0;
	let score = 0;

	for (let i = 0; i < $games.length; i++) {
		const g = $games[i];
		byId.set(g.id, g);
		if (g.steam_id !== null && g.steam_id !== undefined) {
			const existing = bySteamId.get(g.steam_id);
			if (!existing || (!isSteamEmulatorGame(existing) && isSteamEmulatorGame(g))) {
				bySteamId.set(g.steam_id, g);
			}
		}

		const achs = g.achievements ?? [];
		const progress = computeGameProgress(achs, g.achievement_groups);
		const completionPct =
			achs.length === 0
				? 0
				: progress.isPlatinum
					? 100
					: Math.min(99, Math.max(0, Math.round(progress.platinumPct)));
		const unlockedDisplay = progress.totalBase > 0 ? progress.unlockedBase : progress.unlockedAll;
		const totalDisplay =
			progress.totalBase > 0 ? progress.totalBase : progress.totalAll || g.achievements_total || 0;

		totalUnlockedAchievements += progress.unlockedAll;
		totalPossibleAchievements += achs.length > 0 ? progress.totalAll : g.achievements_total || 0;
		totalPlaytimeSeconds += g.playtime_seconds || 0;

		if (achs.length > 0 && progress.isPlatinum) {
			totalCompletedGames += 1;
		}
		if (progress.isPlatinum) {
			score += 250;
		}

		for (let sIdx = 0; sIdx < progress.sections.length; sIdx++) {
			const sectionAchs = progress.sections[sIdx].achievements;
			for (let aIdx = 0; aIdx < sectionAchs.length; aIdx++) {
				const ach = sectionAchs[aIdx];
				if (ach.unlocked) {
					score += getAchievementPoints(ach);
					rarityCounts[getRarityTier7(ach.completionpercentage)] += 1;
				}
			}
		}

		let lastUnlockedTs = 0;
		let hasAnyUnlock = false;
		const fallbackIcon = getGameHeaderUrl(g);
		const gameName = g.name || g.id;

		for (let aIdx = 0; aIdx < achs.length; aIdx++) {
			const ach = achs[aIdx];
			const ts = ach.unlocked_time ?? 0;
			if (ach.unlocked || ts) {
				hasAnyUnlock = true;
			}
			if (ts > lastUnlockedTs) {
				lastUnlockedTs = ts;
			}
			if (ach.unlocked && ts > 0) {
				const len = recentActivity.length;
				if (len < RECENT_ACTIVITY_LIMIT || ts > (recentActivity[len - 1].ach.unlocked_time ?? 0)) {
					const entry: RecentAchievementEntry = {
						ach,
						gameId: g.id,
						gameName,
						fallbackIcon
					};
					let insertAt = len < RECENT_ACTIVITY_LIMIT ? len : len - 1;
					while (insertAt > 0 && ts > (recentActivity[insertAt - 1].ach.unlocked_time ?? 0)) {
						insertAt -= 1;
					}
					if (len < RECENT_ACTIVITY_LIMIT) {
						recentActivity.splice(insertAt, 0, entry);
					} else {
						recentActivity.pop();
						recentActivity.splice(insertAt, 0, entry);
					}
				}
			}
		}

		if (hasAnyUnlock) {
			playedGames.push(g);
		}

		const tagPart = g.tags?.length ? g.tags.join(' ') : '';
		const searchText = `${g.name || ''} ${getPlatformSearchLabel(g)} ${tagPart}`.toLowerCase();

		statsById.set(g.id, {
			progress,
			completionPct,
			isPlatinum: progress.isPlatinum,
			unlockedAll: progress.unlockedAll,
			totalAll: progress.totalAll,
			unlockedBase: progress.unlockedBase,
			totalBase: progress.totalBase,
			unlockedDisplay,
			totalDisplay,
			lastUnlockedTs,
			hasAnyUnlock,
			searchText
		});
	}

	let recentlyPlayed: Game[];
	if (playedGames.length > 0) {
		playedGames.sort((a, b) => {
			const tsA = statsById.get(a.id)?.lastUnlockedTs ?? 0;
			const tsB = statsById.get(b.id)?.lastUnlockedTs ?? 0;
			if (tsB !== tsA) return tsB - tsA;
			return (a.name || '').localeCompare(b.name || '');
		});
		recentlyPlayed = playedGames;
	} else {
		recentlyPlayed = [...$games];
	}

	return {
		byId,
		bySteamId,
		statsById,
		totalUnlockedAchievements,
		totalCompletedGames,
		totalPossibleAchievements,
		totalPlaytimeSeconds,
		profileRank: buildProfileRankFromScore(score),
		rarityCounts,
		recentActivity,
		recentlyPlayed
	};
});

export const totalUnlockedAchievements = derived(
	librarySummary,
	($summary) => $summary.totalUnlockedAchievements
);

export const totalCompletedGames = derived(
	librarySummary,
	($summary) => $summary.totalCompletedGames
);

export const totalPlaytimeSeconds = derived(
	librarySummary,
	($summary) => $summary.totalPlaytimeSeconds
);

export const profileRank = derived(librarySummary, ($summary) => $summary.profileRank);

function areStringArraysEqual(a?: string[], b?: string[]): boolean {
	const lenA = a?.length ?? 0;
	const lenB = b?.length ?? 0;
	if (lenA !== lenB) return false;
	for (let i = 0; i < lenA; i++) {
		if (a![i] !== b![i]) return false;
	}
	return true;
}

function areAchievementGroupsEqual(a?: AchievementGroup[], b?: AchievementGroup[]): boolean {
	if (a === b) return true;
	const lenA = a?.length ?? 0;
	const lenB = b?.length ?? 0;
	if (lenA !== lenB) return false;
	for (let i = 0; i < lenA; i++) {
		const ga = a![i];
		const gb = b![i];
		if (ga === gb) continue;
		if (
			ga.groupid !== gb.groupid ||
			ga.localized_name !== gb.localized_name ||
			ga.dlcappid !== gb.dlcappid ||
			Boolean(ga.archived) !== Boolean(gb.archived) ||
			Boolean(ga.developeronly) !== Boolean(gb.developeronly) ||
			ga.ispublic !== gb.ispublic ||
			ga.order !== gb.order
		) {
			return false;
		}
	}
	return true;
}

function areSourcesEqual(a: SourceType, b: SourceType): boolean {
	if (a === b) return true;
	if (a?.type !== b?.type) return false;
	if (a.type === 'Emulator' && b.type === 'Emulator') {
		return a.value === b.value;
	}
	return true;
}

function areGamesSnapshotsEqual(prev: Game[], next: Game[]): boolean {
	if (prev === next) return true;
	if (prev.length !== next.length) return false;

	for (let i = 0; i < prev.length; i++) {
		const a = prev[i];
		const b = next[i];
		if (a === b) continue;
		if (
			a.id !== b.id ||
			a.name !== b.name ||
			a.steam_id !== b.steam_id ||
			a.achievements_total !== b.achievements_total ||
			(a.playtime_seconds ?? 0) !== (b.playtime_seconds ?? 0) ||
			a.is_favorite !== b.is_favorite ||
			a.path_buf !== b.path_buf ||
			a.game_icon !== b.game_icon ||
			a.steamgrid_icon_url !== b.steamgrid_icon_url ||
			a.header_image_url !== b.header_image_url ||
			a.background_image_url !== b.background_image_url ||
			!areSourcesEqual(a.source, b.source) ||
			!areStringArraysEqual(a.genres, b.genres) ||
			!areStringArraysEqual(a.tags, b.tags) ||
			!areAchievementGroupsEqual(a.achievement_groups, b.achievement_groups)
		) {
			return false;
		}

		const achsA = a.achievements ?? [];
		const achsB = b.achievements ?? [];
		if (achsA.length !== achsB.length) return false;
		for (let j = 0; j < achsA.length; j++) {
			const aa = achsA[j];
			const ab = achsB[j];
			if (aa === ab) continue;
			if (
				aa.key !== ab.key ||
				aa.name !== ab.name ||
				aa.desc !== ab.desc ||
				aa.icon !== ab.icon ||
				aa.icon_gray !== ab.icon_gray ||
				aa.rarity !== ab.rarity ||
				aa.completionpercentage !== ab.completionpercentage ||
				Boolean(aa.hidden) !== Boolean(ab.hidden) ||
				(aa.groupid ?? 0) !== (ab.groupid ?? 0) ||
				Boolean(aa.archived) !== Boolean(ab.archived) ||
				aa.unlocked !== ab.unlocked ||
				(aa.unlocked_time ?? 0) !== (ab.unlocked_time ?? 0) ||
				(aa.progress ?? null) !== (ab.progress ?? null) ||
				(aa.max_progress ?? null) !== (ab.max_progress ?? null) ||
				(aa.note ?? null) !== (ab.note ?? null) ||
				!areStringArraysEqual(aa.tags, ab.tags)
			) {
				return false;
			}
		}
	}

	return true;
}

export async function loadGames(): Promise<void> {
	try {
		const result = await invoke<Game[]>('get_all_games');
		if (result) {
			result.sort((a, b) => (a.name || '').localeCompare(b.name || ''));
			if (!areGamesSnapshotsEqual(get(games), result)) {
				games.set(result);
			}
		} else {
			console.log('No games returned from backend');
		}
	} catch (e) {
		console.error('Failed to load games:', e);
	}
}

export async function syncSteamMetadata(apiKey?: string, sgdbApiKey?: string): Promise<void> {
	if (activeSyncPromise) {
		console.log('[syncSteamMetadata] Sync already in flight — reusing active promise');
		return activeSyncPromise;
	}

	const run = async () => {
		const s = get(settings);
		const effectiveApiKey = apiKey || s.steamApiKey;
		const effectiveSgdbApiKey = sgdbApiKey || s.steamGridDbApiKey;

		console.log('[DEBUG][syncSteamMetadata] Keys:', {
			effectiveApiKeyLen: effectiveApiKey?.length,
			effectiveSgdbApiKeyLen: effectiveSgdbApiKey?.length,
			raUsername: s.raUsername
		});

		isSyncing.set(true);
		try {
			const result = await invoke<Game[]>('sync_steam_metadata', {
				apiKey: effectiveApiKey || '',
				steamId: s.steamId || '',
				raUsername: s.raUsername || '',
				raApiKey: s.raApiKey || '',
				sgdbApiKey: effectiveSgdbApiKey || '',
				language: s.language
			});

			if (result) {
				result.sort((a, b) => (a.name || '').localeCompare(b.name || ''));
				if (!areGamesSnapshotsEqual(get(games), result)) {
					games.set(result);
				}
			}
		} catch (e) {
			console.error('Failed to sync metadata:', e);
		} finally {
			isSyncing.set(false);
			activeSyncPromise = null;
		}
	};

	activeSyncPromise = run();
	return activeSyncPromise;
}

export async function loadAchievements(game: Game): Promise<Achievement[]> {
	try {
		try {
			return await invoke<Achievement[]>('get_achievements_by_id', { gameId: game.id });
		} catch {
			return await invoke<Achievement[]>('get_achievements', { game });
		}
	} catch (e) {
		console.error('Failed to load achievements:', e);
		return [];
	}
}

export function setupAchievementsRealtimeSync(): void {
	if (achievementsSyncInitialized || !isTauriRuntime()) return;
	achievementsSyncInitialized = true;

	void listen<AchievementsUpdatedPayload>('achievements-updated', ({ payload }) => {
		if (!payload || !payload.game_id || !Array.isArray(payload.achievements)) {
			void loadGames();
			return;
		}

		games.update((currentGames) =>
			currentGames.map((game) => {
				if (game.id !== payload.game_id) return game;

				const prevByKey = new Map<string, Achievement>();
				for (const prev of game.achievements ?? []) {
					prevByKey.set(prev.key.trim().toLowerCase(), prev);
				}
				const mergedAchievements = payload.achievements!.map((incoming) => {
					const prev = prevByKey.get(incoming.key.trim().toLowerCase());
					if (!prev) return incoming;
					return {
						...incoming,
						groupid: incoming.groupid ?? prev.groupid,
						archived: incoming.archived ?? prev.archived,
						note: incoming.note !== undefined ? incoming.note : prev.note,
						tags: incoming.tags !== undefined ? incoming.tags : prev.tags
					};
				});
				const total = payload.achievements_total ?? mergedAchievements.length;
				return {
					...game,
					achievements: mergedAchievements,
					achievements_total: total
				};
			})
		);
	});

	void listen<PlaytimeUpdatedPayload>('playtime-updated', ({ payload }) => {
		if (!payload || !payload.game_id) return;
		games.update((currentGames) =>
			currentGames.map((game) =>
				game.id === payload.game_id ? { ...game, playtime_seconds: payload.playtime_seconds } : game
			)
		);
	});
}
