// src/lib/stores/dataCache.ts
import { get, writable, type Writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { HltbData } from './Games.js';

export interface ScreenshotItem {
	filename: string;
	path: string;
	timestamp: number;
	game_id: string | null;
	achievement_key: string | null;
}

export interface ShowcaseAchievementRef {
	game_id: string;
	ach_key: string;
}

export interface ProfileShowcase {
	games: string[];
	achievements: ShowcaseAchievementRef[];
}

export interface PlaySession {
	appid: number;
	game_id: string;
	started_at: number;
	duration_seconds: number;
	unlocked_achievements: string[];
}

function isTauriRuntime(): boolean {
	return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function scheduleIdle(cb: () => void, timeoutMs = 1500, fallbackDelayMs = 400): void {
	if (typeof window === 'undefined') return;
	const win = window as Window & {
		requestIdleCallback?: (callback: () => void, options?: { timeout: number }) => number;
	};
	if (typeof win.requestIdleCallback === 'function') {
		win.requestIdleCallback(cb, { timeout: timeoutMs });
	} else {
		setTimeout(cb, fallbackDelayMs);
	}
}

// --- HLTB Cache ---
export const hltbCache: Writable<Record<string, HltbData>> = writable({});
let hltbCacheLoaded = false;
let hltbCachePromise: Promise<Record<string, HltbData>> | null = null;
const hltbInFlight = new Map<string, Promise<HltbData | null>>();
const hltbAttemptedIds = new Set<string>();
const hltbPrefetchQueue: Array<{ id: string; name: string }> = [];
const hltbQueuedIds = new Set<string>();
let hltbPrefetchScheduled = false;
let hltbPrefetchRunning = false;

export async function ensureHltbCache(force = false): Promise<Record<string, HltbData>> {
	if (!isTauriRuntime()) return get(hltbCache);
	if (hltbCacheLoaded && !force) return get(hltbCache);
	if (hltbCachePromise && !force) return hltbCachePromise;

	const run = async (): Promise<Record<string, HltbData>> => {
		try {
			const cached = await invoke<Record<string, HltbData>>('get_cached_hltb_data');
			if (cached && typeof cached === 'object') {
				hltbCacheLoaded = true;
				hltbCache.update((prev) => ({ ...prev, ...cached }));
				return get(hltbCache);
			}
		} catch {
			// Ignore cache load failure cleanly (e.g. non-Tauri preview)
		} finally {
			hltbCachePromise = null;
		}
		return get(hltbCache);
	};

	hltbCachePromise = run();
	return hltbCachePromise;
}

export function setHltbEntry(gameId: string, data: HltbData): void {
	if (!gameId) return;
	hltbAttemptedIds.add(gameId);
	hltbCache.update((prev) => ({ ...prev, [gameId]: data }));
}

export async function fetchHltbForGame(
	gameId: string,
	gameName: string,
	forceRefresh = false
): Promise<HltbData | null> {
	if (!gameId || !isTauriRuntime()) return get(hltbCache)[gameId] ?? null;

	const current = get(hltbCache);
	if (!forceRefresh && current[gameId]) {
		return current[gameId];
	}

	const existing = hltbInFlight.get(gameId);
	if (existing && !forceRefresh) {
		return existing;
	}

	if (!forceRefresh && hltbAttemptedIds.has(gameId)) {
		return null;
	}

	hltbAttemptedIds.add(gameId);
	const promise = (async (): Promise<HltbData | null> => {
		try {
			const fetched = await invoke<HltbData>('get_hltb_data', {
				gameId,
				gameName,
				forceRefresh
			});
			if (fetched) {
				setHltbEntry(gameId, fetched);
				return fetched;
			}
			return null;
		} catch {
			return null;
		} finally {
			hltbInFlight.delete(gameId);
		}
	})();

	hltbInFlight.set(gameId, promise);
	return promise;
}

async function drainHltbPrefetchQueue(): Promise<void> {
	if (hltbPrefetchRunning || !isTauriRuntime()) return;
	hltbPrefetchRunning = true;

	try {
		await ensureHltbCache();

		while (hltbPrefetchQueue.length > 0) {
			const wave: Array<{ id: string; name: string }> = [];
			const snapshot = get(hltbCache);

			while (wave.length < 2 && hltbPrefetchQueue.length > 0) {
				const candidate = hltbPrefetchQueue.shift()!;
				hltbQueuedIds.delete(candidate.id);
				if (
					snapshot[candidate.id] ||
					hltbAttemptedIds.has(candidate.id) ||
					hltbInFlight.has(candidate.id)
				) {
					continue;
				}
				hltbAttemptedIds.add(candidate.id);
				wave.push(candidate);
			}

			if (wave.length === 0) continue;

			const waveEntries: Array<[string, HltbData]> = [];
			await Promise.all(
				wave.map(async (item) => {
					const req = (async (): Promise<HltbData | null> => {
						try {
							const fetched = await invoke<HltbData>('get_hltb_data', {
								gameId: item.id,
								gameName: item.name,
								forceRefresh: false
							});
							if (fetched) {
								waveEntries.push([item.id, fetched]);
								return fetched;
							}
							return null;
						} catch {
							return null;
						} finally {
							hltbInFlight.delete(item.id);
						}
					})();
					hltbInFlight.set(item.id, req);
					await req;
				})
			);

			if (waveEntries.length > 0) {
				hltbCache.update((prev) => {
					const next = { ...prev };
					for (const [id, data] of waveEntries) {
						next[id] = data;
					}
					return next;
				});
			}
		}
	} finally {
		hltbPrefetchRunning = false;
	}
}

/**
 * Schedules idle-deferred, concurrency-2 HLTB prefetching with batched store updates
 * (one update per wave of up to 2 results) to avoid spamming grid re-renders.
 */
export function prefetchHltbBatch(
	candidates: Array<{ id: string; name: string }>,
	maxCount = 6
): void {
	if (!isTauriRuntime() || maxCount <= 0 || candidates.length === 0) return;

	const current = get(hltbCache);
	let enqueued = 0;

	for (const candidate of candidates) {
		if (enqueued >= maxCount) break;
		if (!candidate.id) continue;
		if (
			current[candidate.id] ||
			hltbAttemptedIds.has(candidate.id) ||
			hltbInFlight.has(candidate.id) ||
			hltbQueuedIds.has(candidate.id)
		) {
			continue;
		}
		hltbQueuedIds.add(candidate.id);
		hltbPrefetchQueue.push(candidate);
		enqueued += 1;
	}

	if (enqueued === 0 || hltbPrefetchScheduled || hltbPrefetchRunning) return;
	hltbPrefetchScheduled = true;
	scheduleIdle(() => {
		hltbPrefetchScheduled = false;
		void drainHltbPrefetchQueue();
	});
}

// --- Screenshots Cache ---
export const screenshotsCache: Writable<{ items: ScreenshotItem[]; loaded: boolean }> = writable({
	items: [],
	loaded: false
});
let screenshotsPromise: Promise<ScreenshotItem[]> | null = null;
let screenshotsListenerInitialized = false;

export async function loadScreenshotsCache(force = false): Promise<ScreenshotItem[]> {
	if (!isTauriRuntime()) return get(screenshotsCache).items;
	const current = get(screenshotsCache);
	if (current.loaded && !force) return current.items;
	if (screenshotsPromise && !force) return screenshotsPromise;

	const run = async (): Promise<ScreenshotItem[]> => {
		try {
			const items = await invoke<ScreenshotItem[]>('get_screenshots');
			const safeItems = Array.isArray(items) ? items : [];
			screenshotsCache.set({ items: safeItems, loaded: true });
			return safeItems;
		} catch (e) {
			console.error('Failed to load screenshots:', e);
			const existing = get(screenshotsCache).items;
			screenshotsCache.set({ items: existing, loaded: true });
			return existing;
		} finally {
			screenshotsPromise = null;
		}
	};

	screenshotsPromise = run();
	return screenshotsPromise;
}

export function initScreenshotsListener(): void {
	if (screenshotsListenerInitialized || !isTauriRuntime()) return;
	screenshotsListenerInitialized = true;
	void listen('screenshot-taken', () => {
		void loadScreenshotsCache(true);
	}).catch(() => {
		screenshotsListenerInitialized = false;
	});
}

// --- Profile Showcase Cache ---
function normalizeProfileShowcase(
	raw: Partial<ProfileShowcase> | null | undefined
): ProfileShowcase {
	const gamesList: string[] = [];
	const seenGames = new Set<string>();
	for (const rawId of raw?.games ?? []) {
		const id = typeof rawId === 'string' ? rawId.trim() : '';
		if (!id || seenGames.has(id)) continue;
		seenGames.add(id);
		gamesList.push(id);
		if (gamesList.length >= 3) break;
	}

	const achList: ShowcaseAchievementRef[] = [];
	const seenAchs = new Set<string>();
	for (const item of raw?.achievements ?? []) {
		const gameId = typeof item?.game_id === 'string' ? item.game_id.trim() : '';
		const achKey = typeof item?.ach_key === 'string' ? item.ach_key.trim() : '';
		if (!gameId || !achKey) continue;
		const dedupKey = `${gameId}:${achKey.toLowerCase()}`;
		if (seenAchs.has(dedupKey)) continue;
		seenAchs.add(dedupKey);
		achList.push({ game_id: gameId, ach_key: achKey });
		if (achList.length >= 3) break;
	}

	return { games: gamesList, achievements: achList };
}

export const profileShowcaseCache: Writable<{ data: ProfileShowcase; loaded: boolean }> = writable({
	data: { games: [], achievements: [] },
	loaded: false
});
let profileShowcasePromise: Promise<ProfileShowcase> | null = null;
let profileShowcaseMutationSeq = 0;

export async function ensureProfileShowcase(force = false): Promise<ProfileShowcase> {
	if (!isTauriRuntime()) return get(profileShowcaseCache).data;
	const current = get(profileShowcaseCache);
	if (current.loaded && !force) return current.data;
	if (profileShowcasePromise && !force) return profileShowcasePromise;

	const seqAtStart = profileShowcaseMutationSeq;
	const run = async (): Promise<ProfileShowcase> => {
		try {
			const loaded = await invoke<ProfileShowcase>('get_profile_showcase');
			const normalized = normalizeProfileShowcase(loaded);
			if (seqAtStart === profileShowcaseMutationSeq) {
				profileShowcaseCache.set({ data: normalized, loaded: true });
			}
			return get(profileShowcaseCache).data;
		} catch (err) {
			console.error('Failed to load profile showcase:', err);
			return get(profileShowcaseCache).data;
		} finally {
			profileShowcasePromise = null;
		}
	};

	profileShowcasePromise = run();
	return profileShowcasePromise;
}

export async function saveProfileShowcase(showcase: ProfileShowcase): Promise<ProfileShowcase> {
	const normalized = normalizeProfileShowcase(showcase);
	profileShowcaseMutationSeq += 1;
	profileShowcaseCache.set({ data: normalized, loaded: true });

	if (!isTauriRuntime()) return normalized;

	try {
		const saved = await invoke<ProfileShowcase>('set_profile_showcase', { showcase: normalized });
		const finalData = normalizeProfileShowcase(saved);
		profileShowcaseCache.set({ data: finalData, loaded: true });
		return finalData;
	} catch (err) {
		console.error('Failed to save profile showcase:', err);
		throw err;
	}
}

// --- Pinned Achievements Cache ---
export const pinnedAchievementsCache: Writable<Record<string, string[]>> = writable({});
let allPinnedLoaded = false;
let allPinnedPromise: Promise<Record<string, string[]>> | null = null;
const gamePinnedInFlight = new Map<string, Promise<string[]>>();
let pinnedListenerInitialized = false;

export async function ensureAllPinned(force = false): Promise<Record<string, string[]>> {
	if (!isTauriRuntime()) return get(pinnedAchievementsCache);
	if (allPinnedLoaded && !force) return get(pinnedAchievementsCache);
	if (allPinnedPromise && !force) return allPinnedPromise;

	const run = async (): Promise<Record<string, string[]>> => {
		try {
			const res = await invoke<Record<string, string[]>>('get_all_pinned_achievements');
			allPinnedLoaded = true;
			pinnedAchievementsCache.set(res && typeof res === 'object' ? res : {});
		} catch {
			// Ignore outside Tauri or transient failure
		} finally {
			allPinnedPromise = null;
		}
		return get(pinnedAchievementsCache);
	};

	allPinnedPromise = run();
	return allPinnedPromise;
}

export async function ensureGamePinned(gameId: string): Promise<string[]> {
	if (!gameId) return [];
	const current = get(pinnedAchievementsCache);
	if (allPinnedLoaded || gameId in current) {
		return current[gameId] ?? [];
	}
	if (!isTauriRuntime()) return [];

	const existing = gamePinnedInFlight.get(gameId);
	if (existing) return existing;

	const promise = (async (): Promise<string[]> => {
		try {
			const pins = await invoke<string[]>('get_pinned_achievements', { gameId });
			const safePins = Array.isArray(pins) ? pins : [];
			pinnedAchievementsCache.update((prev) => ({ ...prev, [gameId]: safePins }));
			return safePins;
		} catch {
			return get(pinnedAchievementsCache)[gameId] ?? [];
		} finally {
			gamePinnedInFlight.delete(gameId);
		}
	})();

	gamePinnedInFlight.set(gameId, promise);
	return promise;
}

export async function togglePinnedCached(gameId: string, achKey: string): Promise<string[]> {
	if (!gameId || !achKey || !isTauriRuntime()) {
		return get(pinnedAchievementsCache)[gameId] ?? [];
	}
	const updated = await invoke<string[]>('toggle_pinned_achievement', { gameId, achKey });
	const safePins = Array.isArray(updated) ? updated : [];
	pinnedAchievementsCache.update((prev) => ({ ...prev, [gameId]: safePins }));
	return safePins;
}

export function initPinnedListener(): void {
	if (pinnedListenerInitialized || !isTauriRuntime()) return;
	pinnedListenerInitialized = true;
	void listen<{ game_id: string; pins: string[] }>('pinned-achievements-updated', (ev) => {
		const payload = ev.payload;
		if (payload?.game_id) {
			pinnedAchievementsCache.update((prev) => ({
				...prev,
				[payload.game_id]: Array.isArray(payload.pins) ? payload.pins : []
			}));
		}
	}).catch(() => {
		pinnedListenerInitialized = false;
	});
}

// --- Play Sessions Cache ---
function mergePlaySessions(existing: PlaySession[], incoming: PlaySession[]): PlaySession[] {
	const byKey = new Map<string, PlaySession>();
	for (const s of existing) {
		byKey.set(`${s.started_at}:${s.appid}:${s.game_id}`, s);
	}
	for (const s of incoming) {
		byKey.set(`${s.started_at}:${s.appid}:${s.game_id}`, s);
	}
	return Array.from(byKey.values()).sort((a, b) => b.started_at - a.started_at);
}

export const playSessionsCache: Writable<{ items: PlaySession[]; loaded: boolean }> = writable({
	items: [],
	loaded: false
});
let playSessionsPromise: Promise<PlaySession[]> | null = null;
let playSessionsListenerInitialized = false;

export async function ensurePlaySessions(force = false): Promise<PlaySession[]> {
	if (!isTauriRuntime()) return get(playSessionsCache).items;
	const current = get(playSessionsCache);
	if (current.loaded && !force) return current.items;
	if (playSessionsPromise && !force) return playSessionsPromise;

	const run = async (): Promise<PlaySession[]> => {
		try {
			const res = await invoke<PlaySession[]>('get_play_sessions');
			const incoming = Array.isArray(res) ? res : [];
			playSessionsCache.update((prev) => ({
				items: mergePlaySessions(prev.items, incoming),
				loaded: true
			}));
		} catch {
			playSessionsCache.update((prev) => ({ items: prev.items, loaded: true }));
		} finally {
			playSessionsPromise = null;
		}
		return get(playSessionsCache).items;
	};

	playSessionsPromise = run();
	return playSessionsPromise;
}

export function initPlaySessionsListener(): void {
	if (playSessionsListenerInitialized || !isTauriRuntime()) return;
	playSessionsListenerInitialized = true;
	void listen<PlaySession>('play-session-recorded', (ev) => {
		const payload = ev.payload;
		if (payload && typeof payload.started_at === 'number') {
			playSessionsCache.update((prev) => ({
				items: mergePlaySessions(prev.items, [payload]),
				loaded: prev.loaded
			}));
		}
	}).catch(() => {
		playSessionsListenerInitialized = false;
	});
}

// --- Idle Prewarm ---
let warmScheduled = false;

/**
 * Registers global cache event listeners once and schedules non-blocking idle
 * preloading of secondary stores so page navigations render instantly from RAM.
 */
export function warmSecondaryCaches(): void {
	if (!isTauriRuntime()) return;
	initScreenshotsListener();
	initPinnedListener();
	initPlaySessionsListener();

	if (warmScheduled) return;
	warmScheduled = true;

	scheduleIdle(() => {
		void ensureHltbCache();
		void ensureAllPinned();
		void ensureProfileShowcase();
		void ensurePlaySessions();
		void loadScreenshotsCache();
	});
}
