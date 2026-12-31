<script lang="ts">
	// src/routes/overlay/+page.svelte
	import { onMount } from 'svelte';
	import { listen } from '@tauri-apps/api/event';
	import { getCurrentWindow, currentMonitor } from '@tauri-apps/api/window';
	import { LogicalPosition } from '@tauri-apps/api/dpi';
	import { Store } from '@tauri-apps/plugin-store';
	import { invoke, convertFileSrc } from '@tauri-apps/api/core';
	import AchievementNotif from '$lib/AchievementNotif.svelte';
	import HudTracker from '$lib/HudTracker.svelte';
	import { DEFAULTS, normalizeNotifStyle, type NotifStyle } from '$lib/stores/settings.js';
	import { calibrateAccentForTheme } from '$lib/utils/achievementHelpers.js';

	type WindowPosition =
		| 'top-left'
		| 'top-center'
		| 'top-right'
		| 'bottom-left'
		| 'bottom-center'
		| 'bottom-right';

	interface Achievement {
		name?: string;
		desc?: string;
		icon?: string;
		rarity?: string;
		completionpercentage?: number;
		unlocked?: number;
		total?: number;
		is_platinum?: boolean;
		test?: boolean;
		game_id?: string;
		ach_key?: string;
		is_progress?: boolean;
		progress_current?: number;
		progress_max?: number;
		progress_milestone?: number;
	}

	interface HudAchievement {
		key: string;
		name: string;
		desc: string;
		icon: string;
		icon_gray: string;
		unlocked: boolean;
		unlocked_time: number | null;
		progress?: number | null;
		max_progress?: number | null;
		rarity?: number | string | null;
		completionpercentage?: string | number | null;
		pinned?: boolean;
		note?: string | null;
		tags?: string[];
	}

	interface HudData {
		game_id: string;
		game_name: string;
		achievements: HudAchievement[];
		pinned_keys: string[];
		remaining_hours?: number | null;
	}

	const NOTIF_WIDTH = 480;
	const NOTIF_HEIGHT = 560;
	const MARGIN = 24;
	const VALID_POSITIONS: readonly WindowPosition[] = [
		'top-left',
		'top-center',
		'top-right',
		'bottom-left',
		'bottom-center',
		'bottom-right'
	];
	const DEFAULT_POSITION: WindowPosition = DEFAULTS.windowPosition;
	const DEFAULT_SOUND = DEFAULTS.notificationSound;
	const DEFAULT_VOLUME = DEFAULTS.notificationVolume;
	const DEFAULT_ACCENT = DEFAULTS.accentColor;

	function normalizeWindowPosition(val: unknown): WindowPosition {
		if (typeof val === 'string' && (VALID_POSITIONS as readonly string[]).includes(val)) {
			return val as WindowPosition;
		}
		return DEFAULTS.windowPosition;
	}

	function isCustomAccent(color: string): boolean {
		const normalized = color.trim().toLowerCase();
		return normalized !== '' && normalized !== '#ffffff' && normalized !== '#18181b';
	}

	let settingsStorePromise: Promise<Store> | null = null;

	function resolveThemeValue(themeSetting: string | null | undefined): 'dark' | 'light' {
		if (themeSetting === 'light' || themeSetting === 'dark') return themeSetting;
		if (typeof window !== 'undefined' && window.matchMedia) {
			return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
		}
		return 'dark';
	}

	async function getSettingsStore(): Promise<Store> {
		if (!settingsStorePromise) {
			settingsStorePromise = Store.load('settings.json');
		}
		return settingsStorePromise;
	}

	async function getOverlayPreferences(): Promise<{
		windowPosition: WindowPosition;
		notifStyle: NotifStyle;
		notificationSound: string;
		progressSound: string;
		platinumSound: string;
		notificationVolume: number;
		accentColor: string;
		theme: 'dark' | 'light';
	}> {
		let values: Record<string, unknown>;
		try {
			const store = await getSettingsStore();
			await store.reload().catch(() => {});
			try {
				values = Object.fromEntries(await store.entries<unknown>());
			} catch {
				const [
					windowPosition,
					notif_style,
					notificationSound,
					progressSound,
					platinumSound,
					notificationVolume,
					accentColor,
					theme
				] = await Promise.all([
					store.get<unknown>('windowPosition').catch(() => undefined),
					store.get<unknown>('notif_style').catch(() => undefined),
					store.get<unknown>('notificationSound').catch(() => undefined),
					store.get<unknown>('progressSound').catch(() => undefined),
					store.get<unknown>('platinumSound').catch(() => undefined),
					store.get<unknown>('notificationVolume').catch(() => undefined),
					store.get<unknown>('accentColor').catch(() => undefined),
					store.get<unknown>('theme').catch(() => undefined)
				]);
				values = {
					windowPosition,
					notif_style,
					notificationSound,
					progressSound,
					platinumSound,
					notificationVolume,
					accentColor,
					theme
				};
			}
		} catch {
			settingsStorePromise = null;
			return {
				windowPosition: DEFAULT_POSITION,
				notifStyle: DEFAULTS.notif_style,
				notificationSound: DEFAULT_SOUND,
				progressSound: DEFAULTS.progressSound,
				platinumSound: DEFAULTS.platinumSound,
				notificationVolume: DEFAULT_VOLUME,
				accentColor: DEFAULT_ACCENT,
				theme: resolveThemeValue('system')
			};
		}

		return {
			windowPosition: normalizeWindowPosition(values.windowPosition),
			notifStyle: normalizeNotifStyle(values.notif_style),
			notificationSound:
				typeof values.notificationSound === 'string' && values.notificationSound.length > 0
					? values.notificationSound
					: DEFAULT_SOUND,
			progressSound:
				typeof values.progressSound === 'string' && values.progressSound.length > 0
					? values.progressSound
					: DEFAULTS.progressSound,
			platinumSound:
				typeof values.platinumSound === 'string' && values.platinumSound.length > 0
					? values.platinumSound
					: DEFAULTS.platinumSound,
			notificationVolume:
				typeof values.notificationVolume === 'number' && Number.isFinite(values.notificationVolume)
					? Math.max(0, Math.min(1, values.notificationVolume))
					: DEFAULT_VOLUME,
			accentColor:
				typeof values.accentColor === 'string' && values.accentColor.trim().length > 0
					? values.accentColor
					: DEFAULT_ACCENT,
			theme: resolveThemeValue(typeof values.theme === 'string' ? values.theme : null)
		};
	}

	function playNotificationSound(filename: string, volume: number): void {
		if (!filename || filename === 'none') return;
		const src = filename.startsWith('custom:')
			? convertFileSrc(filename.slice('custom:'.length))
			: '/sounds/' + encodeURIComponent(filename);
		const audio = new Audio(src);
		audio.volume = volume;
		audio.play().catch(() => {});
	}

	async function positionOverlay(pos: WindowPosition): Promise<WindowPosition> {
		const safePos = normalizeWindowPosition(pos);
		const win = getCurrentWindow();
		const monitor = await currentMonitor().catch(() => null);
		if (!monitor) return safePos;

		const sw = monitor.size.width / monitor.scaleFactor;
		const sh = monitor.size.height / monitor.scaleFactor;
		const ox = monitor.position.x / monitor.scaleFactor;
		const oy = monitor.position.y / monitor.scaleFactor;
		const inner = await win.innerSize().catch(() => null);
		const winW = inner && inner.width > 0 ? inner.width / monitor.scaleFactor : NOTIF_WIDTH;
		const winH = inner && inner.height > 0 ? inner.height / monitor.scaleFactor : NOTIF_HEIGHT;

		let x: number;
		let y: number;

		switch (safePos) {
			case 'top-left':
				x = ox + MARGIN;
				y = oy + MARGIN;
				break;
			case 'top-center':
				x = ox + (sw - winW) / 2;
				y = oy + MARGIN;
				break;
			case 'top-right':
				x = ox + sw - winW - MARGIN;
				y = oy + MARGIN;
				break;
			case 'bottom-left':
				x = ox + MARGIN;
				y = oy + sh - winH - MARGIN;
				break;
			case 'bottom-center':
				x = ox + (sw - winW) / 2;
				y = oy + sh - winH - MARGIN;
				break;
			case 'bottom-right':
				x = ox + sw - winW - MARGIN;
				y = oy + sh - winH - MARGIN;
				break;
		}

		x = Math.max(ox, Math.min(x, ox + Math.max(0, sw - winW)));
		y = Math.max(oy, Math.min(y, oy + Math.max(0, sh - winH)));

		try {
			await win.setPosition(new LogicalPosition(Math.round(x), Math.round(y)));
		} catch (e) {
			console.error('Failed to position overlay window:', e);
		}
		// Re-assert HWND_TOPMOST after moving so fullscreen games don't cover the overlay
		await invoke('raise_overlay').catch(() => {});
		return safePos;
	}

	let achievement = $state<Achievement | null>(null);
	let visible = $state(false);
	let position = $state<WindowPosition>(DEFAULT_POSITION);
	let notifStyle = $state<NotifStyle>(DEFAULTS.notif_style);
	let accentColor = $state(DEFAULT_ACCENT);
	let overlayTheme = $state<'dark' | 'light'>('dark');

	let calibratedAccent = $derived(
		isCustomAccent(accentColor) ? calibrateAccentForTheme(accentColor, overlayTheme) : null
	);

	$effect(() => {
		if (typeof document === 'undefined') return;
		const root = document.documentElement;
		root.setAttribute('data-theme', overlayTheme);
		root.style.colorScheme = overlayTheme;
		if (!calibratedAccent) {
			root.style.removeProperty('--accent-default');
			root.style.removeProperty('--accent');
			root.style.removeProperty('--accent-text');
			root.style.removeProperty('--active-bg');
			root.style.removeProperty('--active-text');
			root.style.removeProperty('--accent-soft');
			root.style.removeProperty('--accent-border');
			root.style.removeProperty('--accent-glow');
			return;
		}
		const { accent, text } = calibratedAccent;
		root.style.setProperty('--accent-default', accent);
		root.style.setProperty('--accent', accent);
		root.style.setProperty('--accent-text', text);
		root.style.setProperty('--active-bg', accent);
		root.style.setProperty('--active-text', text);
		root.style.setProperty('--accent-soft', `color-mix(in srgb, ${accent} 15%, transparent)`);
		root.style.setProperty('--accent-border', `color-mix(in srgb, ${accent} 42%, transparent)`);
		root.style.setProperty('--accent-glow', `color-mix(in srgb, ${accent} 26%, transparent)`);
	});

	let hudVisible = $state(false);
	let hudGameName = $state('');
	let hudItems = $state<HudAchievement[]>([]);
	let hudTotalCount = $state(0);
	let hudUnlockedCount = $state(0);
	let hudPinnedKeys = $state<string[]>([]);
	let hudRemainingHours = $state<number | null>(null);

	async function refreshAppearancePreferences(): Promise<void> {
		const prefs = await getOverlayPreferences();
		accentColor = prefs.accentColor;
		overlayTheme = prefs.theme;
		notifStyle = prefs.notifStyle;
	}

	async function refreshHudData(): Promise<void> {
		try {
			const data = await invoke<HudData | null>('get_hud_data', {
				fallbackGameId:
					typeof localStorage !== 'undefined'
						? localStorage.getItem('accolade:selected-game:v1')
						: null
			});
			if (!data) {
				hudGameName = '';
				hudItems = [];
				hudTotalCount = 0;
				hudUnlockedCount = 0;
				hudPinnedKeys = [];
				hudRemainingHours = null;
				return;
			}
			hudGameName = data.game_name;
			hudTotalCount = data.achievements.length;
			hudUnlockedCount = data.achievements.filter(
				(a) => a.unlocked || Boolean(a.unlocked_time)
			).length;
			hudPinnedKeys = data.pinned_keys ?? [];
			hudRemainingHours = data.remaining_hours ?? null;

			const pinSet = new Set(hudPinnedKeys.map((k) => k.trim().toLowerCase()));
			if (pinSet.size > 0) {
				hudItems = data.achievements
					.filter((a) => pinSet.has(a.key.trim().toLowerCase()))
					.slice(0, 4)
					.map((a) => ({ ...a, pinned: true }));
			} else {
				hudItems = data.achievements.filter((a) => !a.unlocked && !a.unlocked_time).slice(0, 3);
			}
		} catch (e) {
			console.error('Failed to refresh HUD data:', e);
		}
	}

	async function toggleHud(): Promise<void> {
		if (!hudVisible) {
			await refreshAppearancePreferences();
			await positionOverlay('top-left');
			await refreshHudData();
			hudVisible = true;
		} else {
			hudVisible = false;
		}
	}

	let queue: Achievement[] = [];
	let processingQueue = false;

	async function processQueue() {
		if (processingQueue || queue.length === 0) return;
		processingQueue = true;

		while (queue.length > 0) {
			const payload = queue.shift()!;

			visible = false;
			achievement = null;

			const prefs = await getOverlayPreferences();
			accentColor = prefs.accentColor;
			overlayTheme = prefs.theme;
			notifStyle = prefs.notifStyle;
			const resolvedPosition = await positionOverlay(prefs.windowPosition);

			const soundToPlay = payload.is_progress
				? prefs.progressSound
				: payload.is_platinum
					? prefs.platinumSound
					: prefs.notificationSound;
			playNotificationSound(soundToPlay, prefs.notificationVolume);

			await new Promise((resolve) => requestAnimationFrame(resolve));

			position = resolvedPosition;
			achievement = payload;
			visible = true;

			// Wait for animation to finish before taking screenshot
			await new Promise((resolve) => setTimeout(resolve, 500));

			if (
				!achievement.test &&
				!achievement.is_progress &&
				achievement.game_id &&
				achievement.ach_key
			) {
				try {
					await invoke('capture_automatic_screenshot', {
						gameId: achievement.game_id,
						achKey: achievement.ach_key
					});
				} catch (e) {
					console.error('Failed to take automatic screenshot:', e);
				}
			}

			const holdMs = payload.is_progress ? 3000 : 5100;
			await new Promise((resolve) => setTimeout(resolve, holdMs));

			visible = false;
			await new Promise((resolve) => setTimeout(resolve, 600));
		}

		if (hudVisible) {
			await positionOverlay('top-left');
		}
		processingQueue = false;
	}

	onMount(() => {
		const cleanups: Array<() => void> = [];

		void refreshAppearancePreferences();

		const enqueueAchievement = (event: { payload: Achievement }) => {
			queue.push(event.payload);
			processQueue();
		};

		listen<Achievement>('achievement-notif', enqueueAchievement).then((fn) => cleanups.push(fn));
		listen<Achievement>('achievement-progress-notif', enqueueAchievement).then((fn) =>
			cleanups.push(fn)
		);

		listen('toggle-hud', () => {
			void toggleHud();
		}).then((fn) => cleanups.push(fn));

		listen('achievements-updated', () => {
			if (hudVisible) void refreshHudData();
		}).then((fn) => cleanups.push(fn));

		listen('pinned-achievements-updated', () => {
			if (hudVisible) void refreshHudData();
		}).then((fn) => cleanups.push(fn));

		listen('running-game-changed', () => {
			if (hudVisible) void refreshHudData();
		}).then((fn) => cleanups.push(fn));

		listen('settings-updated', () => {
			void refreshAppearancePreferences();
		}).then((fn) => cleanups.push(fn));

		return () => {
			for (const fn of cleanups) fn();
		};
	});
</script>

<div
	class="overlay-viewport"
	class:align-bottom={Boolean(visible && achievement && position.startsWith('bottom-'))}
	class:align-right={Boolean(visible && achievement && position.endsWith('-right'))}
	class:align-center={Boolean(visible && achievement && position.endsWith('-center'))}
	data-theme={overlayTheme}
>
	{#if visible && achievement}
		<AchievementNotif {achievement} {visible} {position} {notifStyle} />
	{:else if hudVisible}
		<HudTracker
			visible={hudVisible}
			gameName={hudGameName}
			achievements={hudItems}
			totalCount={hudTotalCount}
			unlockedCount={hudUnlockedCount}
			pinnedKeys={hudPinnedKeys}
			remainingHours={hudRemainingHours}
		/>
	{/if}
</div>

<style>
	.overlay-viewport {
		box-sizing: border-box;
		width: 100%;
		height: 100%;
		padding: 0;
		background: transparent;
		pointer-events: none;
		overflow: visible;
		display: flex;
		flex-direction: column;
		justify-content: flex-start;
		align-items: flex-start;
	}

	.overlay-viewport.align-bottom {
		justify-content: flex-end;
	}

	.overlay-viewport.align-right {
		align-items: flex-end;
	}

	.overlay-viewport.align-center {
		align-items: center;
	}
</style>
