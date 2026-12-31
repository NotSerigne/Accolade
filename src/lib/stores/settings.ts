// src/lib/stores/settings.ts
import { emit } from '@tauri-apps/api/event';
import { Store } from '@tauri-apps/plugin-store';
import { writable } from 'svelte/store';
import { calibrateAccentForTheme } from '../utils/achievementHelpers.js';

export type NotifStyle = 'accolade' | 'ps5' | 'xbox360' | 'steamdeck' | 'retro';

export interface NotifAchievement {
	name?: string;
	desc?: string;
	icon?: string;
	rarity?: string;
	is_platinum?: boolean;
	completionpercentage?: number;
	unlocked?: number;
	total?: number;
	unlocked_time?: number;
	is_progress?: boolean;
	progress_current?: number;
	progress_max?: number;
	progress_milestone?: number;
}

export const NOTIF_STYLES: readonly NotifStyle[] = [
	'accolade',
	'ps5',
	'xbox360',
	'steamdeck',
	'retro'
];

export function normalizeNotifStyle(value: unknown): NotifStyle {
	if (typeof value === 'string' && (NOTIF_STYLES as readonly string[]).includes(value)) {
		return value as NotifStyle;
	}
	return 'accolade';
}

export interface AppSettings {
	steamId: string;
	steamApiKey: string;
	raUsername: string;
	raApiKey: string;
	steamGridDbApiKey: string;
	searchPaths: string[];
	language: 'fr' | 'en' | 'es' | 'de' | 'it';
	setupCompleted: boolean;
	windowPosition:
		| 'top-left'
		| 'top-center'
		| 'top-right'
		| 'bottom-left'
		| 'bottom-center'
		| 'bottom-right';
	notif_style: NotifStyle;
	notificationSound: string;
	progressSound: string;
	platinumSound: string;
	notificationVolume: number;
	theme: 'dark' | 'light' | 'system';
	accentColor: string;
	dynamicTheme: boolean;
	launchOnStartup: boolean;
	startMinimized: boolean;
	minimizeToTray: boolean;
	screenshotShortcut: string;
	hudShortcut: string;
	discordRpc: boolean;
	replayBuffer: boolean;
}

export const DEFAULTS: AppSettings = {
	steamId: '',
	steamApiKey: '',
	raUsername: '',
	raApiKey: '',
	steamGridDbApiKey: '',
	searchPaths: [],
	language: 'fr',
	setupCompleted: false,
	windowPosition: 'bottom-right',
	notif_style: 'accolade',
	notificationSound: 'Steam.mp3',
	progressSound: 'Steamdeck.mp3',
	platinumSound: 'PS5 Platinum.mp3',
	notificationVolume: 0.7,
	theme: 'dark',
	accentColor: '#ffffff',
	dynamicTheme: false,
	launchOnStartup: false,
	startMinimized: false,
	minimizeToTray: false,
	screenshotShortcut: 'F12',
	hudShortcut: 'Alt+A',
	discordRpc: true,
	replayBuffer: false
};

const THEME_CACHE_KEY = 'accolade:theme:v1';

interface CalibratedThemeAccent {
	accent: string;
	text: string;
}

type ThemeCache = Pick<AppSettings, 'theme' | 'accentColor'> & {
	language?: AppSettings['language'];
	setupCompleted?: boolean;
	hasApiKeys?: boolean;
	calibrated?: {
		dark: CalibratedThemeAccent;
		light: CalibratedThemeAccent;
	};
};

const VALID_LANGUAGES = new Set<AppSettings['language']>(['fr', 'en', 'es', 'de', 'it']);

function normalizeLanguageHint(value: unknown): AppSettings['language'] | undefined {
	return typeof value === 'string' && VALID_LANGUAGES.has(value as AppSettings['language'])
		? (value as AppSettings['language'])
		: undefined;
}

function isCustomAccent(accentColor: string): boolean {
	const normalized = accentColor.trim().toLowerCase();
	return normalized !== '' && normalized !== '#ffffff' && normalized !== '#18181b';
}

export function readThemeCache(): ThemeCache | null {
	if (typeof localStorage === 'undefined') return null;

	try {
		const raw = localStorage.getItem(THEME_CACHE_KEY);
		if (!raw) return null;

		const parsed = JSON.parse(raw) as Partial<ThemeCache>;
		const theme =
			parsed.theme === 'light' || parsed.theme === 'dark' || parsed.theme === 'system'
				? parsed.theme
				: null;
		const accentColor = typeof parsed.accentColor === 'string' ? parsed.accentColor : null;

		if (!theme || !accentColor) return null;
		const language = normalizeLanguageHint(parsed.language);
		const setupCompleted =
			typeof parsed.setupCompleted === 'boolean' ? parsed.setupCompleted : undefined;
		const hasApiKeys = typeof parsed.hasApiKeys === 'boolean' ? parsed.hasApiKeys : undefined;
		return {
			theme,
			accentColor,
			...(language ? { language } : {}),
			...(setupCompleted !== undefined ? { setupCompleted } : {}),
			...(hasApiKeys !== undefined ? { hasApiKeys } : {})
		};
	} catch {
		return null;
	}
}

function writeThemeCache(s: AppSettings): void {
	if (typeof localStorage === 'undefined') return;

	try {
		const cache: ThemeCache = {
			theme: s.theme,
			accentColor: s.accentColor,
			language: normalizeLanguageHint(s.language) ?? DEFAULTS.language,
			setupCompleted: Boolean(s.setupCompleted),
			hasApiKeys: Boolean(s.steamApiKey.trim() || s.steamGridDbApiKey.trim())
		};
		if (isCustomAccent(s.accentColor)) {
			cache.calibrated = {
				dark: calibrateAccentForTheme(s.accentColor, 'dark'),
				light: calibrateAccentForTheme(s.accentColor, 'light')
			};
		}
		localStorage.setItem(THEME_CACHE_KEY, JSON.stringify(cache));
	} catch {
		// empty
	}
}

const initialCache = readThemeCache();
const INITIAL_SETTINGS: AppSettings = {
	...DEFAULTS,
	...(initialCache
		? {
				theme: initialCache.theme,
				accentColor: initialCache.accentColor,
				...(initialCache.language ? { language: initialCache.language } : {}),
				...(initialCache.setupCompleted !== undefined
					? { setupCompleted: initialCache.setupCompleted }
					: {})
			}
		: {})
};

export const settings = writable<AppSettings>(INITIAL_SETTINGS);

let store: Store | null = null;
let removeSystemThemeListener: (() => void) | null = null;
let hasLoadedFromStore = false;

async function getStore(): Promise<Store> {
	if (!store) {
		store = await Store.load('settings.json');
	}
	return store;
}

function normalizeSound(value: unknown, fallback: string): string {
	return typeof value === 'string' && value.length > 0 ? value : fallback;
}

export async function loadSettings(): Promise<void> {
	if (!hasLoadedFromStore && initialCache) {
		applyTheme(INITIAL_SETTINGS);
	}

	const s = await getStore();
	const saved: Partial<AppSettings> = {};
	const validKeys = new Set<string>(Object.keys(DEFAULTS));
	const entries = await s.entries<unknown>();

	for (const [key, val] of entries) {
		if (validKeys.has(key) && val !== null && val !== undefined) {
			(saved as Record<string, unknown>)[key] = val;
		}
	}

	const merged: AppSettings = {
		...DEFAULTS,
		...saved,
		language: normalizeLanguageHint(saved.language) ?? DEFAULTS.language,
		notif_style: normalizeNotifStyle(saved.notif_style),
		notificationSound: normalizeSound(saved.notificationSound, DEFAULTS.notificationSound),
		progressSound: normalizeSound(saved.progressSound, DEFAULTS.progressSound),
		platinumSound: normalizeSound(saved.platinumSound, DEFAULTS.platinumSound)
	};
	hasLoadedFromStore = true;
	settings.set(merged);
	applyTheme(merged);
	writeThemeCache(merged);
}

export async function saveSettings(next: AppSettings): Promise<void> {
	const normalized: AppSettings = {
		...next,
		notif_style: normalizeNotifStyle(next.notif_style),
		notificationSound: normalizeSound(next.notificationSound, DEFAULTS.notificationSound),
		progressSound: normalizeSound(next.progressSound, DEFAULTS.progressSound),
		platinumSound: normalizeSound(next.platinumSound, DEFAULTS.platinumSound)
	};
	const s = await getStore();
	await Promise.all(Object.entries(normalized).map(([key, val]) => s.set(key, val)));
	await s.save();
	settings.set(normalized);
	applyTheme(normalized);
	writeThemeCache(normalized);
	if (typeof window !== 'undefined') {
		try {
			await emit('settings-updated');
		} catch {
			// Ignore when running outside Tauri webview context
		}
	}
}

function syncAccentVariables(
	root: HTMLElement,
	accentColor: string,
	resolvedTheme: 'dark' | 'light'
): void {
	if (!isCustomAccent(accentColor)) {
		root.style.removeProperty('--accent-default');
		root.style.removeProperty('--accent');
		root.style.removeProperty('--accent-text');
		root.style.removeProperty('--active-bg');
		root.style.removeProperty('--active-text');
		return;
	}
	const { accent, text } = calibrateAccentForTheme(accentColor, resolvedTheme);
	root.style.setProperty('--accent-default', accent);
	root.style.setProperty('--accent', accent);
	root.style.setProperty('--accent-text', text);
	root.style.setProperty('--active-bg', accent);
	root.style.setProperty('--active-text', text);
}

export function applyTheme(s: AppSettings): void {
	if (typeof document === 'undefined') return;

	const root = document.documentElement;
	const mediaQuery =
		typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)') : null;
	const prefersDark = mediaQuery ? mediaQuery.matches : true;
	const resolvedTheme: 'dark' | 'light' =
		s.theme === 'system' ? (prefersDark ? 'dark' : 'light') : s.theme;

	root.lang = s.language || 'fr';
	root.setAttribute('data-theme', resolvedTheme);
	root.style.colorScheme = resolvedTheme;
	syncAccentVariables(root, s.accentColor, resolvedTheme);

	if (removeSystemThemeListener) {
		removeSystemThemeListener();
		removeSystemThemeListener = null;
	}

	if (!mediaQuery || s.theme !== 'system') return;

	const onChange = () => {
		const nextTheme: 'dark' | 'light' = mediaQuery.matches ? 'dark' : 'light';
		root.setAttribute('data-theme', nextTheme);
		root.style.colorScheme = nextTheme;
		syncAccentVariables(root, s.accentColor, nextTheme);
	};
	mediaQuery.addEventListener('change', onChange);
	removeSystemThemeListener = () => mediaQuery.removeEventListener('change', onChange);
}
