// src/lib/stores/selectedGame.ts
import { writable, derived, get } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { games, librarySummary } from './Games.js';
import type { Game } from './Games.js';
import { steamUser } from './user.js';
import { settings, saveSettings } from './settings.js';

const SELECTED_GAME_KEY = 'accolade:selected-game:v1';

function getInitialSelectedGameId(): string | null {
	if (typeof localStorage === 'undefined') return null;
	return localStorage.getItem(SELECTED_GAME_KEY);
}

export const selectedGameId = writable<string | null>(getInitialSelectedGameId());

selectedGameId.subscribe((id) => {
	if (typeof localStorage !== 'undefined' && id) {
		localStorage.setItem(SELECTED_GAME_KEY, id);
	}
});

export const selectedGame = derived([librarySummary, selectedGameId], ([$summary, $id]) =>
	$id ? ($summary.byId.get($id) ?? null) : null
);

export async function toggleGameFavorite(gameId: string) {
	try {
		const isFavorite = await invoke<boolean>('toggle_game_favorite', { gameId });
		games.update(($games) =>
			$games.map((g) => (g.id === gameId ? { ...g, is_favorite: isFavorite } : g))
		);
	} catch (err) {
		console.error('Failed to toggle favorite:', err);
	}
}

export function applyGameTheme(gameId: string): void {
	selectedGameId.set(gameId);
	const current = get(settings);
	if (!current.dynamicTheme) {
		const next = { ...current, dynamicTheme: true };
		settings.set(next);
		void saveSettings(next);
	}
}

const THEME_COLOR_STORAGE_KEY = 'accolade:theme-colors:v1';
const HEX_COLOR_RE = /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/;
const colorCache = new Map<string, string>();
const themeColorCache = new Map<string, Promise<string | null>>();
let storedColorCache: Record<string, string> | null = null;
let colorPersistTimer: ReturnType<typeof setTimeout> | null = null;

function readStoredColorCache(): Record<string, string> {
	if (storedColorCache !== null) return storedColorCache;
	if (typeof localStorage === 'undefined') {
		storedColorCache = {};
		return storedColorCache;
	}
	try {
		const raw = localStorage.getItem(THEME_COLOR_STORAGE_KEY);
		if (!raw) {
			storedColorCache = {};
			return storedColorCache;
		}
		const parsed = JSON.parse(raw);
		storedColorCache =
			parsed && typeof parsed === 'object' ? (parsed as Record<string, string>) : {};
		return storedColorCache;
	} catch {
		storedColorCache = {};
		return storedColorCache;
	}
}

function flushColorCachePersist(): void {
	if (colorPersistTimer !== null) {
		clearTimeout(colorPersistTimer);
		colorPersistTimer = null;
	}
	if (!storedColorCache || typeof localStorage === 'undefined') return;
	try {
		localStorage.setItem(THEME_COLOR_STORAGE_KEY, JSON.stringify(storedColorCache));
	} catch {
		// Ignore storage quota errors
	}
}

let colorFlushRegistered = false;

function schedulePersistColorCache(): void {
	if (typeof localStorage === 'undefined') return;
	if (!colorFlushRegistered && typeof window !== 'undefined') {
		colorFlushRegistered = true;
		window.addEventListener('pagehide', flushColorCachePersist);
	}
	if (colorPersistTimer !== null) return;
	colorPersistTimer = setTimeout(flushColorCachePersist, 150);
}

function cacheThemeColor(imageUrl: string, color: string): void {
	colorCache.set(imageUrl, color);
	const stored = readStoredColorCache();
	stored[imageUrl] = color;
	schedulePersistColorCache();
}

/**
 * Extracts the dominant color from an image and adjusts it for visibility.
 */
export function extractGameThemeColor(imageUrl: string): Promise<string | null> {
	if (!imageUrl) return Promise.resolve(null);

	const memCached = colorCache.get(imageUrl);
	if (memCached) return Promise.resolve(memCached);

	const storedCached = readStoredColorCache()[imageUrl];
	if (typeof storedCached === 'string' && storedCached) {
		colorCache.set(imageUrl, storedCached);
		return Promise.resolve(storedCached);
	}

	const cached = themeColorCache.get(imageUrl);
	if (cached) return cached;

	const fallbackToBackend = async (): Promise<string | null> => {
		try {
			const backendColor = await invoke<string>('extract_game_theme_color', { imageUrl });
			const trimmed = typeof backendColor === 'string' ? backendColor.trim() : '';
			if (HEX_COLOR_RE.test(trimmed)) {
				cacheThemeColor(imageUrl, trimmed);
				return trimmed;
			}
		} catch (err) {
			console.error('Backend theme color extraction failed:', err);
		}
		themeColorCache.delete(imageUrl);
		return null;
	};

	const promise = new Promise<string | null>((resolve) => {
		const img = new Image();
		img.crossOrigin = 'Anonymous';
		img.src = imageUrl;

		img.onload = () => {
			try {
				const canvas = document.createElement('canvas');
				const ctx = canvas.getContext('2d');
				if (!ctx) {
					void fallbackToBackend().then(resolve);
					return;
				}

				// Downscale the image for performance during analysis
				canvas.width = 40;
				canvas.height = 40;
				ctx.drawImage(img, 0, 0, 40, 40);

				const data = ctx.getImageData(0, 0, 40, 40).data;
				let r = 0,
					g = 0,
					b = 0,
					count = 0;

				// Average colors for a simple and fast dominant tone
				for (let i = 0; i < data.length; i += 4) {
					const alpha = data[i + 3];
					if (alpha < 150) continue; // Ignore pixels that are too transparent

					r += data[i];
					g += data[i + 1];
					b += data[i + 2];
					count++;
				}

				if (count === 0) {
					void fallbackToBackend().then(resolve);
					return;
				}

				r = Math.floor(r / count);
				g = Math.floor(g / count);
				b = Math.floor(b / count);

				// Adjust the color so it stays readable on dark backgrounds
				const [h, s, l] = rgbToHsl(r, g, b);

				// Boost saturation if it is too low
				const finalS = Math.max(s, 0.5);
				// Keep luminance visible on dark backgrounds
				const finalL = Math.max(Math.min(l, 0.65), 0.45);

				const [fR, fG, fB] = hslToRgb(h, finalS, finalL);
				const color = `rgb(${fR}, ${fG}, ${fB})`;
				cacheThemeColor(imageUrl, color);
				resolve(color);
			} catch {
				void fallbackToBackend().then(resolve);
			}
		};

		img.onerror = () => {
			void fallbackToBackend().then(resolve);
		};
	});

	themeColorCache.set(imageUrl, promise);
	return promise;
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
	r /= 255;
	g /= 255;
	b /= 255;
	const max = Math.max(r, g, b),
		min = Math.min(r, g, b);
	let h = 0,
		s = 0;
	const l = (max + min) / 2;

	if (max !== min) {
		const d = max - min;
		s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
		switch (max) {
			case r:
				h = (g - b) / d + (g < b ? 6 : 0);
				break;
			case g:
				h = (b - r) / d + 2;
				break;
			case b:
				h = (r - g) / d + 4;
				break;
		}
		h /= 6;
	}
	return [h, s, l];
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
	let r, g, b;
	if (s === 0) {
		r = g = b = l;
	} else {
		const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
		const p = 2 * l - q;
		r = hueToRgb(p, q, h + 1 / 3);
		g = hueToRgb(p, q, h);
		b = hueToRgb(p, q, h - 1 / 3);
	}
	return [Math.round(r * 255), Math.round(g * 255), Math.round(b * 255)];
}

function hueToRgb(p: number, q: number, t: number) {
	if (t < 0) t += 1;
	if (t > 1) t -= 1;
	if (t < 1 / 6) return p + (q - p) * 6 * t;
	if (t < 1 / 2) return q;
	if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
	return p;
}

export async function addGameTag(gameId: string, tag: string) {
	try {
		await invoke('add_game_tag', { gameId, tag });
		games.update(($games) =>
			$games.map((g) => {
				if (g.id === gameId) {
					const tags = [...g.tags];
					if (!tags.includes(tag)) tags.push(tag);
					return { ...g, tags };
				}
				return g;
			})
		);
	} catch (err) {
		console.error('Failed to add tag:', err);
	}
}

export async function removeGameTag(gameId: string, tag: string) {
	try {
		await invoke('remove_game_tag', { gameId, tag });
		games.update(($games) =>
			$games.map((g) => {
				if (g.id === gameId) {
					return { ...g, tags: g.tags.filter((t) => t !== tag) };
				}
				return g;
			})
		);
	} catch (err) {
		console.error('Failed to remove tag:', err);
	}
}

export function calculateAdvancedStats(gamesList: Game[]) {
	const allUnlocked = gamesList.flatMap((g) => g.achievements?.filter((a) => a.unlocked) || []);

	// Rarest achievement
	const rarest = allUnlocked
		.filter((a) => a.completionpercentage && !isNaN(parseFloat(a.completionpercentage)))
		.sort((a, b) => parseFloat(a.completionpercentage) - parseFloat(b.completionpercentage))[0];

	// Success by day/week
	const dailyMap: Record<string, number> = {};
	const weeklyMap: Record<string, number> = {};

	allUnlocked.forEach((a) => {
		if (!a.unlocked_time) return;
		const d = new Date(a.unlocked_time * 1000);
		const dayKey = d.toISOString().split('T')[0];
		dailyMap[dayKey] = (dailyMap[dayKey] || 0) + 1;

		// Week calculation aligned with Sunday (like the stats page)
		const startOfWeek = new Date(d.getTime());
		startOfWeek.setDate(d.getDate() - d.getDay());
		startOfWeek.setHours(0, 0, 0, 0);
		const weekKey = startOfWeek.toISOString().split('T')[0];
		weeklyMap[weekKey] = (weeklyMap[weekKey] || 0) + 1;
	});

	const maxDayCount = Math.max(0, ...Object.values(dailyMap));
	const maxWeekCount = Math.max(0, ...Object.values(weeklyMap));
	const totalRemaining =
		gamesList.reduce((acc, g) => acc + (g.achievements_total || 0), 0) - allUnlocked.length;

	return {
		rarestAchievement: rarest ? { name: rarest.name, pct: rarest.completionpercentage } : null,
		maxAchievementsInDay: maxDayCount,
		maxAchievementsInWeek: maxWeekCount,
		totalRemaining,
		totalUnlocked: allUnlocked.length
	};
}

export async function exportProfile() {
	try {
		const $games = get(games);
		const $user = get(steamUser);
		const advancedStats = calculateAdvancedStats($games);

		const exportData = {
			user: $user,
			games: $games,
			stats: advancedStats,
			exported_at: new Date().toISOString()
		};
		const data = JSON.stringify(exportData, null, 2);
		const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
		const filename = `profile-export-${timestamp}.json`;
		const path = await invoke<string>('export_to_json', { data, filename });
		return path;
	} catch (err) {
		console.error('Export failed:', err);
		throw err;
	}
}

export async function exportGame(game: Game) {
	try {
		const data = JSON.stringify(game, null, 2);
		const safeName = game.name.replace(/[^a-z0-9]/gi, '_').toLowerCase();
		const filename = `game-export-${safeName}.json`;
		const path = await invoke<string>('export_to_json', { data, filename });
		return path;
	} catch (err) {
		console.error('Game export failed:', err);
		throw err;
	}
}

export async function openProfilesFolder() {
	try {
		await invoke('open_profiles_dir');
	} catch (err) {
		console.error('Failed to open profiles folder:', err);
	}
}

export async function exportSummaryPdf(title: string, content: string) {
	try {
		const timestamp = new Date().toISOString().replace(/[:.]/g, '-');
		const filename = `summary-${timestamp}.pdf`;
		const path = await invoke<string>('export_to_pdf', { title, content, filename });
		return path;
	} catch (err) {
		console.error('PDF export failed:', err);
		throw err;
	}
}
