<script lang="ts">
	// src/lib/Settings.svelte
	import { getVersion } from '@tauri-apps/api/app';
	import { invoke, convertFileSrc } from '@tauri-apps/api/core';
	import { emit } from '@tauri-apps/api/event';
	import { open, save as saveDialog } from '@tauri-apps/plugin-dialog';
	import { get } from 'svelte/store';
	import AchievementNotif from '$lib/AchievementNotif.svelte';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import { syncSteamMetadata, loadGames, games, totalCompletedGames } from '$lib/stores/Games.js';
	import {
		i18n,
		languageOptions,
		rarityLabelByIndex,
		type TranslationKey
	} from '$lib/stores/i18n.js';
	import {
		exportProfile,
		openProfilesFolder,
		exportSummaryPdf,
		calculateAdvancedStats
	} from '$lib/stores/selectedGame.js';
	import {
		settings,
		saveSettings,
		applyTheme,
		type AppSettings,
		type NotifAchievement,
		type NotifStyle
	} from '$lib/stores/settings.js';
	import { settingsOpen } from '$lib/stores/ui.js';
	import { updateState, checkForUpdates, installUpdate, retryUpdate } from '$lib/stores/update.js';
	import { refreshSteamUser, steamUser } from '$lib/stores/user.js';
	import { calibrateAccentForTheme } from '$lib/utils/achievementHelpers.js';

	type SettingsTab = 'steam' | 'paths' | 'notifications' | 'behavior' | 'appearance' | 'backup';
	type NoticeKind = 'success' | 'error' | 'info';
	type SoundSettingKey = 'notificationSound' | 'progressSound' | 'platinumSound';
	type PreviewKind = 'normal' | 'progress' | 'platinum';

	interface DefaultSearchPath {
		emulator: string;
		path: string;
		exists: boolean;
	}

	const initialSettings = get(settings);
	const initialLanguage = initialSettings.language;

	let draft = $state<AppSettings>({
		...initialSettings,
		searchPaths: [...initialSettings.searchPaths]
	});

	let activeTab = $state<SettingsTab>('steam');
	let isSaving = $state(false);
	let saveError = $state('');
	let actionNotice = $state<{ text: string; kind: NoticeKind } | null>(null);
	let noticeTimer: ReturnType<typeof setTimeout> | null = null;
	let apiKeyVisible = $state(false);
	let sgdbKeyVisible = $state(false);
	let raKeyVisible = $state(false);
	let previewAudio = $state<HTMLAudioElement | null>(null);
	let previewingSound = $state('');
	let previewingSlot = $state<string>('');
	let previewKind = $state<PreviewKind>('normal');
	let isRecordingShortcut = $state(false);
	let isRecordingHudShortcut = $state(false);
	let appVersion = $state('');
	let customSounds = $state<Array<{ filename: string; path: string }>>([]);
	let defaultSearchPaths = $state<DefaultSearchPath[]>([]);
	let showAllDefaultPaths = $state(false);
	let systemPrefersDark = $state(
		typeof window !== 'undefined' ? window.matchMedia('(prefers-color-scheme: dark)').matches : true
	);

	const detectedDefaultPaths = $derived(defaultSearchPaths.filter((entry) => entry.exists));
	const hasMissingDefaultPaths = $derived(
		detectedDefaultPaths.length > 0 && detectedDefaultPaths.length < defaultSearchPaths.length
	);
	const visibleDefaultPaths = $derived(
		showAllDefaultPaths || detectedDefaultPaths.length === 0
			? defaultSearchPaths
			: detectedDefaultPaths
	);

	const resolvedPreviewTheme = $derived<'dark' | 'light'>(
		draft.theme === 'system' ? (systemPrefersDark ? 'dark' : 'light') : draft.theme
	);

	const isCustomDraftAccent = $derived.by(() => {
		const raw = draft.accentColor.trim().toLowerCase();
		return raw !== '' && raw !== '#ffffff' && raw !== '#18181b';
	});

	const previewAccent = $derived.by(() => {
		if (!isCustomDraftAccent) {
			return resolvedPreviewTheme === 'light'
				? { accent: '#18181b', text: '#ffffff' }
				: { accent: '#ffffff', text: '#1b1b1b' };
		}
		return calibrateAccentForTheme(draft.accentColor, resolvedPreviewTheme);
	});

	const previewStageStyle = $derived.by(() => {
		if (!isCustomDraftAccent) return undefined;
		const { accent, text } = previewAccent;
		return [
			`--accent: ${accent}`,
			`--accent-text: ${text}`,
			`--active-bg: ${accent}`,
			`--active-text: ${text}`,
			`--accent-soft: color-mix(in srgb, ${accent} 15%, transparent)`,
			`--accent-border: color-mix(in srgb, ${accent} 42%, transparent)`,
			`--accent-glow: color-mix(in srgb, ${accent} 26%, transparent)`
		].join('; ');
	});

	const categoryTabs = $derived<FilterPillItem[]>([
		{ id: 'steam', label: $i18n.t('settings.tab.steam') },
		{ id: 'paths', label: $i18n.t('settings.tab.paths') },
		{ id: 'notifications', label: $i18n.t('settings.tab.notifications') },
		{ id: 'behavior', label: $i18n.t('settings.tab.behavior') },
		{ id: 'appearance', label: $i18n.t('settings.tab.appearance') },
		{ id: 'backup', label: $i18n.t('settings.tab.backup') }
	]);

	const themeOptions = $derived<FilterPillItem[]>([
		{ id: 'dark', label: $i18n.t('setup.theme.dark') },
		{ id: 'light', label: $i18n.t('setup.theme.light') },
		{ id: 'system', label: $i18n.t('setup.theme.system') }
	]);

	const notifStyleOptions: Array<{ value: NotifStyle; labelKey: TranslationKey }> = [
		{ value: 'accolade', labelKey: 'settings.notifStyle.accolade' },
		{ value: 'ps5', labelKey: 'settings.notifStyle.ps5' },
		{ value: 'xbox360', labelKey: 'settings.notifStyle.xbox360' },
		{ value: 'steamdeck', labelKey: 'settings.notifStyle.steamdeck' },
		{ value: 'retro', labelKey: 'settings.notifStyle.retro' }
	];

	const notifStyleItems = $derived<FilterPillItem[]>(
		notifStyleOptions.map((opt) => ({
			id: opt.value,
			label: $i18n.t(opt.labelKey)
		}))
	);

	const previewKindItems = $derived<FilterPillItem[]>([
		{ id: 'normal', label: $i18n.t('settings.previewNormal') },
		{ id: 'progress', label: $i18n.t('settings.previewProgress') },
		{ id: 'platinum', label: $i18n.t('settings.previewPlatinum') }
	]);

	const accentPresets = [
		{ labelKey: 'settings.accent.monochrome', value: '#ffffff' },
		{ labelKey: 'settings.accent.gold', value: '#c8a96e' },
		{ labelKey: 'settings.accent.blue', value: '#4ac8ff' },
		{ labelKey: 'settings.accent.green', value: '#3ddc84' },
		{ labelKey: 'settings.accent.purple', value: '#a78bfa' },
		{ labelKey: 'settings.accent.red', value: '#ff6b6b' },
		{ labelKey: 'settings.accent.orange', value: '#fb923c' }
	] as const;

	const soundSlots: Array<{ key: SoundSettingKey; labelKey: TranslationKey }> = [
		{ key: 'notificationSound', labelKey: 'settings.normalSound' },
		{ key: 'progressSound', labelKey: 'settings.progressSound' },
		{ key: 'platinumSound', labelKey: 'settings.platinumSound' }
	];

	const soundOptions: Array<{ value: string; label?: string; labelKey?: TranslationKey }> = [
		{ value: 'none', labelKey: 'setup.sound.none' },
		{ value: 'PS4.mp3', label: 'PS4' },
		{ value: 'PS5.mp3', label: 'PS5' },
		{ value: 'PS5 Platinum.mp3', label: 'PS5 Platinum' },
		{ value: 'Steam.mp3', label: 'Steam' },
		{ value: 'Steamdeck.mp3', label: 'Steam Deck' },
		{ value: 'Windows 8.mp3', label: 'Windows 8' },
		{ value: 'Windows 10.mp3', label: 'Windows 10' },
		{ value: 'Windows 11.mp3', label: 'Windows 11' },
		{ value: 'Xbox.mp3', label: 'Xbox' },
		{ value: 'Xbox Rare.mp3', label: 'Xbox Rare' }
	];

	const positionOptions = [
		{ value: 'top-left', labelKey: 'setup.position.top-left', style: 'grid-area: 1 / 1 / 2 / 2;' },
		{
			value: 'top-center',
			labelKey: 'setup.position.top-center',
			style: 'grid-area: 1 / 2 / 2 / 3;'
		},
		{
			value: 'top-right',
			labelKey: 'setup.position.top-right',
			style: 'grid-area: 1 / 3 / 2 / 4;'
		},
		{
			value: 'bottom-left',
			labelKey: 'setup.position.bottom-left',
			style: 'grid-area: 3 / 1 / 4 / 2;'
		},
		{
			value: 'bottom-center',
			labelKey: 'setup.position.bottom-center',
			style: 'grid-area: 3 / 2 / 4 / 3;'
		},
		{
			value: 'bottom-right',
			labelKey: 'setup.position.bottom-right',
			style: 'grid-area: 3 / 3 / 4 / 4;'
		}
	] as const;

	const previewAchievement = $derived.by<NotifAchievement>(() => {
		if (previewKind === 'progress') {
			return {
				name: $i18n.t('settings.previewData.progressName'),
				desc: $i18n.t('settings.previewData.progressDesc'),
				is_progress: true,
				progress_current: 50,
				progress_max: 100,
				progress_milestone: 50
			};
		}
		if (previewKind === 'platinum') {
			return {
				name: $i18n.t('settings.previewData.platinumName'),
				desc: $i18n.t('settings.previewData.platinumDesc'),
				rarity: $i18n.t('notif.platinum'),
				completionpercentage: 0.4,
				unlocked: 50,
				total: 50,
				unlocked_time: 1714470000,
				is_platinum: true,
				is_progress: false
			};
		}
		return {
			name: $i18n.t('settings.previewData.normalName'),
			desc: $i18n.t('settings.previewData.normalDesc'),
			rarity: rarityLabelByIndex($i18n.language, 4),
			completionpercentage: 2.5,
			unlocked: 12,
			total: 50,
			unlocked_time: 1714470000,
			is_platinum: false,
			is_progress: false
		};
	});

	function showNotice(text: string, kind: NoticeKind = 'info'): void {
		actionNotice = { text, kind };
		if (noticeTimer) clearTimeout(noticeTimer);
		noticeTimer = setTimeout(() => {
			actionNotice = null;
			noticeTimer = null;
		}, 5000);
	}

	function dismissNotice(): void {
		if (noticeTimer) {
			clearTimeout(noticeTimer);
			noticeTimer = null;
		}
		actionNotice = null;
	}

	function handleTabChange(id: string): void {
		if (
			id === 'steam' ||
			id === 'paths' ||
			id === 'notifications' ||
			id === 'behavior' ||
			id === 'appearance' ||
			id === 'backup'
		) {
			activeTab = id;
			isRecordingShortcut = false;
			isRecordingHudShortcut = false;
		}
	}

	function handleThemeChange(id: string): void {
		if (id === 'dark' || id === 'light' || id === 'system') {
			draft.theme = id;
		}
	}

	function handleNotifStyleChange(id: string): void {
		if (
			id === 'accolade' ||
			id === 'ps5' ||
			id === 'xbox360' ||
			id === 'steamdeck' ||
			id === 'retro'
		) {
			draft.notif_style = id;
		}
	}

	function handlePreviewKindChange(id: string): void {
		if (id === 'normal' || id === 'progress' || id === 'platinum') {
			previewKind = id;
		}
	}

	function stopPreviewAudio(): void {
		if (previewAudio) {
			previewAudio.pause();
			previewAudio = null;
		}
		previewingSound = '';
		previewingSlot = '';
	}

	$effect(() => {
		return () => {
			if (noticeTimer) clearTimeout(noticeTimer);
			stopPreviewAudio();
		};
	});

	$effect(() => {
		if (typeof window === 'undefined') return;
		const mq = window.matchMedia('(prefers-color-scheme: dark)');
		systemPrefersDark = mq.matches;
		const onChange = (e: MediaQueryListEvent) => {
			systemPrefersDark = e.matches;
		};
		mq.addEventListener('change', onChange);
		return () => mq.removeEventListener('change', onChange);
	});

	$effect(() => {
		applyTheme({ ...draft });
	});

	$effect.pre(() => {
		if (draft.language) {
			settings.set({ ...get(settings), language: draft.language });
		}
	});

	async function refreshCustomSounds(): Promise<void> {
		try {
			customSounds = await invoke<Array<{ filename: string; path: string }>>('get_custom_sounds');
		} catch {
			customSounds = [];
		}
	}

	async function loadAppVersion(): Promise<void> {
		try {
			appVersion = await getVersion();
		} catch {
			appVersion = '';
		}
	}

	async function loadDefaultSearchPaths(): Promise<void> {
		try {
			defaultSearchPaths = await invoke<DefaultSearchPath[]>('get_default_search_paths');
		} catch {
			defaultSearchPaths = [];
		}
	}

	void refreshCustomSounds();
	void loadAppVersion();
	void loadDefaultSearchPaths();

	async function handleImportSound(targetKey: SoundSettingKey): Promise<void> {
		try {
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Audio', extensions: ['mp3', 'wav', 'ogg', 'm4a'] }]
			});
			if (typeof selected === 'string') {
				const imported = await invoke<{ filename: string; path: string }>('import_custom_sound', {
					sourcePath: selected
				});
				await refreshCustomSounds();
				draft[targetKey] = 'custom:' + imported.path;
				showNotice(imported.filename, 'success');
			}
		} catch (e) {
			console.error('Import sound failed:', e);
			showNotice(String(e), 'error');
		}
	}

	async function handleCreateBackup(): Promise<void> {
		try {
			const dest = await saveDialog({
				defaultPath: 'accolade-backup-' + new Date().toISOString().slice(0, 10) + '.zip',
				filters: [{ name: 'ZIP Backup', extensions: ['zip'] }]
			});
			if (dest) {
				const saved = await invoke<string>('create_backup_zip', { destPath: dest });
				showNotice(saved, 'success');
			}
		} catch (e) {
			console.error('Backup failed:', e);
			showNotice(String(e), 'error');
		}
	}

	async function handleRestoreBackup(): Promise<void> {
		try {
			const src = await open({
				multiple: false,
				filters: [{ name: 'ZIP Backup', extensions: ['zip'] }]
			});
			if (typeof src === 'string') {
				const count = await invoke<number>('restore_backup_zip', { zipPath: src });
				await refreshCustomSounds();
				await loadGames();
				showNotice(get(i18n).t('settings.backupRestoreSuccess', { count }), 'success');
			}
		} catch (e) {
			console.error('Restore failed:', e);
			showNotice(String(e), 'error');
		}
	}

	function handleWindowKeydown(e: KeyboardEvent): void {
		if (isRecordingShortcut || isRecordingHudShortcut) {
			if (e.key === 'Escape') {
				e.preventDefault();
				e.stopPropagation();
				isRecordingShortcut = false;
				isRecordingHudShortcut = false;
				return;
			}
			handleShortcutKeydown(e);
			return;
		}

		if (e.key === 'Escape' && !isSaving) {
			e.preventDefault();
			close();
		}
	}

	function handleShortcutKeydown(e: KeyboardEvent): void {
		if (!isRecordingShortcut && !isRecordingHudShortcut) return;
		e.preventDefault();
		e.stopPropagation();

		const modifiers: string[] = [];
		if (e.ctrlKey) modifiers.push('Ctrl');
		if (e.shiftKey) modifiers.push('Shift');
		if (e.altKey) modifiers.push('Alt');
		if (e.metaKey) modifiers.push('Super');

		let key = e.key;
		if (key === 'Control' || key === 'Shift' || key === 'Alt' || key === 'Meta') {
			key = '';
		} else if (key === ' ') {
			key = 'Space';
		} else if (key.length === 1) {
			key = key.toUpperCase();
		}

		const parts = [...modifiers];
		if (key) parts.push(key);

		if (parts.length > 0) {
			if (isRecordingHudShortcut) {
				draft.hudShortcut = parts.join('+');
			} else {
				draft.screenshotShortcut = parts.join('+');
			}
		}
	}

	function normalizeSearchPath(p: string): string {
		const unified = p.trim().replace(/\\/g, '/');
		const stripped = unified.replace(/\/+$/, '');
		return (stripped || (unified ? '/' : '')).toLowerCase();
	}

	async function addPath(): Promise<void> {
		try {
			const selected = await open({ directory: true, multiple: false });
			if (typeof selected !== 'string') return;
			const normalized = normalizeSearchPath(selected);
			if (!normalized) return;
			if (defaultSearchPaths.some((entry) => normalizeSearchPath(entry.path) === normalized)) {
				showNotice(get(i18n).t('settings.pathAlreadyDefault'), 'info');
				return;
			}
			if (draft.searchPaths.some((p) => normalizeSearchPath(p) === normalized)) {
				showNotice(get(i18n).t('settings.pathAlreadyAdded'), 'info');
				return;
			}
			draft.searchPaths = [...draft.searchPaths, selected];
		} catch (e) {
			console.error('Failed to add search path:', e);
		}
	}

	function removePath(path: string): void {
		draft.searchPaths = draft.searchPaths.filter((p) => p !== path);
	}

	function setWindowPosition(value: AppSettings['windowPosition']): void {
		draft.windowPosition = value;
	}

	function previewSound(filename: string, slotKey = ''): void {
		const isSameSlot = previewingSlot === slotKey && previewingSound === filename;
		stopPreviewAudio();
		if (!filename || filename === 'none' || isSameSlot) {
			return;
		}
		let src: string;
		if (filename.startsWith('custom:')) {
			const rawPath = filename.slice('custom:'.length);
			try {
				src = convertFileSrc(rawPath);
			} catch {
				src = rawPath;
			}
		} else {
			src = '/sounds/' + encodeURIComponent(filename);
		}
		const audio = new Audio(src);
		audio.volume = draft.notificationVolume;
		previewAudio = audio;
		previewingSound = filename;
		previewingSlot = slotKey;
		audio.play().catch(() => {});
		audio.addEventListener('ended', () => {
			previewingSound = '';
			previewingSlot = '';
			previewAudio = null;
		});
	}

	async function persistOverlayTestPreferences(): Promise<void> {
		const { Store } = await import('@tauri-apps/plugin-store');
		const store = await Store.load('settings.json');
		await store.set('windowPosition', draft.windowPosition);
		await store.set('notif_style', draft.notif_style);
		await store.set('notificationSound', draft.notificationSound);
		await store.set('progressSound', draft.progressSound);
		await store.set('platinumSound', draft.platinumSound);
		await store.set('notificationVolume', draft.notificationVolume);
		await store.set('accentColor', draft.accentColor);
		await store.set('theme', draft.theme);
		await store.save();
		await emit('settings-updated').catch(() => {});
	}

	async function invokeOverlayTest(
		commandName: 'test_achievement_notif' | 'test_progress_notif'
	): Promise<void> {
		try {
			await persistOverlayTestPreferences();
			await invoke(commandName);
		} catch (error) {
			console.error(`Test notification (${commandName}) failed:`, error);
			saveError = get(i18n).t('setup.errorTest', {
				details: error instanceof Error ? error.message : String(error)
			});
		}
	}

	function testNotification(): Promise<void> {
		return invokeOverlayTest('test_achievement_notif');
	}

	function testProgressNotification(): Promise<void> {
		return invokeOverlayTest('test_progress_notif');
	}

	async function handleTestManualScreenshot(): Promise<void> {
		try {
			await invoke('capture_manual_screenshot');
		} catch (e) {
			console.error('Test screenshot failed:', e);
		}
	}

	async function handleOpenProfilesFolder(): Promise<void> {
		try {
			await openProfilesFolder();
		} catch (e) {
			console.error('Open profiles folder failed:', e);
		}
	}

	async function handleExport(): Promise<void> {
		try {
			const path = await exportProfile();
			showNotice(path, 'success');
		} catch {
			showNotice(get(i18n).t('setup.errorSave', { details: '' }), 'error');
		}
	}

	async function handleExportPdf(): Promise<void> {
		try {
			const gamesList = get(games);
			const user = get(steamUser);
			const stats = calculateAdvancedStats(gamesList);

			const title = `${get(i18n).t('settings.reportTitle')} ${user?.personaname || get(i18n).t('settings.unknownPlayer')}`;
			let content = `${get(i18n).t('settings.reportDate')}: ${new Date().toLocaleDateString()}\n`;
			content += `${get(i18n).t('settings.reportPlayer')}: ${user?.personaname || get(i18n).t('settings.unknownPlayer')} (SteamID: ${user?.steamid || get(i18n).t('compare.na')})\n\n`;

			content += `${get(i18n).t('settings.reportGlobalStats')}\n`;
			content += `${get(i18n).t('settings.reportTotalGames')}: ${gamesList.length}\n`;
			content += `${get(i18n).t('settings.reportUnlocked')}: ${stats.totalUnlocked}\n`;
			content += `${get(i18n).t('settings.reportRemaining')}: ${stats.totalRemaining}\n`;
			content += `${get(i18n).t('settings.reportCompletedGames')}: ${get(totalCompletedGames)}\n\n`;

			content += `${get(i18n).t('settings.reportRecords')}\n`;
			content += `${get(i18n).t('settings.reportRarest')}: ${stats.rarestAchievement ? `${stats.rarestAchievement.name} (${stats.rarestAchievement.pct}%)` : get(i18n).t('compare.na')}\n`;
			content += `${get(i18n).t('settings.reportOneDay')}: ${get(i18n).t('settings.reportAchievementsCount', { count: stats.maxAchievementsInDay })}\n`;
			content += `${get(i18n).t('settings.reportOneWeek')}: ${get(i18n).t('settings.reportAchievementsCount', { count: stats.maxAchievementsInWeek })}\n\n`;

			content += `${get(i18n).t('settings.reportGameDetails')}\n`;
			content += `------------------\n`;
			gamesList.forEach((g) => {
				const unlocked = g.achievements?.filter((a) => a.unlocked).length || 0;
				const total = g.achievements_total || 0;
				content += `${g.name}: ${unlocked}/${total} (${total > 0 ? Math.round((unlocked / total) * 100) : 0}%)\n`;
			});

			const path = await exportSummaryPdf(title, content);
			showNotice(path, 'success');
		} catch (err) {
			console.error('PDF Export Error:', err);
			showNotice(get(i18n).t('setup.errorSave', { details: String(err) }), 'error');
		}
	}

	async function save(): Promise<void> {
		if (isSaving) return;

		isSaving = true;
		saveError = '';

		try {
			const prev = get(settings);
			const previousShortcut = prev.screenshotShortcut;
			const previousHudShortcut = prev.hudShortcut;
			const next: AppSettings = {
				steamId: draft.steamId,
				steamApiKey: draft.steamApiKey,
				raUsername: draft.raUsername,
				raApiKey: draft.raApiKey,
				steamGridDbApiKey: draft.steamGridDbApiKey,
				searchPaths: [...draft.searchPaths],
				language: draft.language,
				setupCompleted: draft.setupCompleted,
				windowPosition: draft.windowPosition,
				notif_style: draft.notif_style,
				notificationSound: draft.notificationSound,
				progressSound: draft.progressSound,
				platinumSound: draft.platinumSound,
				notificationVolume: draft.notificationVolume,
				theme: draft.theme,
				accentColor: draft.accentColor,
				dynamicTheme: draft.dynamicTheme,
				launchOnStartup: draft.launchOnStartup,
				startMinimized: draft.startMinimized,
				minimizeToTray: draft.minimizeToTray,
				screenshotShortcut: draft.screenshotShortcut,
				hudShortcut: draft.hudShortcut,
				discordRpc: draft.discordRpc,
				replayBuffer: draft.replayBuffer
			};
			await saveSettings(next);

			try {
				await invoke('update_screenshot_shortcut', { shortcutStr: next.screenshotShortcut });
			} catch (err) {
				console.error('Failed to update screenshot shortcut:', err);
				draft.screenshotShortcut = previousShortcut;
				await saveSettings({ ...next, screenshotShortcut: previousShortcut });
				const details = err instanceof Error ? err.message : String(err);
				saveError = get(i18n).t('settings.shortcutError', { details });
				return;
			}

			try {
				await invoke('update_hud_shortcut', { shortcutStr: next.hudShortcut });
			} catch (err) {
				console.error('Failed to update HUD shortcut:', err);
				draft.hudShortcut = previousHudShortcut;
				await saveSettings({ ...next, hudShortcut: previousHudShortcut });
				const details = err instanceof Error ? err.message : String(err);
				saveError = get(i18n).t('settings.shortcutError', { details });
				return;
			}

			try {
				if (next.launchOnStartup) {
					await invoke('enable_autostart');
				} else {
					await invoke('disable_autostart');
				}
			} catch (e) {
				console.warn('Failed to configure autostart:', e);
			}

			const userCredentialsChanged =
				prev.steamId !== next.steamId || prev.steamApiKey !== next.steamApiKey;
			const searchPathsChanged =
				prev.searchPaths.length !== next.searchPaths.length ||
				prev.searchPaths.some((p, i) => p !== next.searchPaths[i]);
			const metadataConfigChanged =
				userCredentialsChanged ||
				prev.raUsername !== next.raUsername ||
				prev.raApiKey !== next.raApiKey ||
				prev.steamGridDbApiKey !== next.steamGridDbApiKey ||
				initialLanguage !== next.language ||
				prev.language !== next.language ||
				searchPathsChanged;

			if (userCredentialsChanged) {
				void refreshSteamUser();
			}
			if (metadataConfigChanged) {
				void syncSteamMetadata(next.steamApiKey, next.steamGridDbApiKey);
			}
			stopPreviewAudio();
			settingsOpen.set(false);
		} catch (error) {
			const details = error instanceof Error ? error.message : String(error);
			saveError = get(i18n).t('setup.errorSave', { details });
			console.error('Failed to save settings:', error);
		} finally {
			isSaving = false;
		}
	}

	function close(): void {
		stopPreviewAudio();
		const current = get(settings);
		if (current.language !== initialLanguage) {
			settings.set({ ...current, language: initialLanguage });
		}
		applyTheme({ ...get(settings) });
		settingsOpen.set(false);
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="settings-shell">
	<header class="settings-header">
		<h1 id="settings-title" class="settings-title">{$i18n.t('settings.title')}</h1>
		<button
			type="button"
			class="close-btn"
			onclick={close}
			aria-label={$i18n.t('button.close')}
			title={$i18n.t('button.close')}
			disabled={isSaving}
		>
			<svg
				width="15"
				height="15"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2.2"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"
			>
				<line x1="18" y1="6" x2="6" y2="18" />
				<line x1="6" y1="6" x2="18" y2="18" />
			</svg>
		</button>
	</header>

	<div class="settings-tabs">
		<FilterPills
			items={categoryTabs}
			activeId={activeTab}
			onchange={handleTabChange}
			ariaLabel={$i18n.t('settings.title')}
		/>
	</div>

	{#if saveError}
		<div class="banner banner-error" role="alert">{saveError}</div>
	{/if}

	{#if actionNotice}
		<div class="banner banner-{actionNotice.kind}" role="status" aria-live="polite">
			<span class="banner-text">{actionNotice.text}</span>
			<button
				type="button"
				class="banner-close"
				onclick={dismissNotice}
				aria-label={$i18n.t('button.close')}
			>
				<svg
					width="12"
					height="12"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2.4"
					aria-hidden="true"
				>
					<line x1="18" y1="6" x2="6" y2="18" />
					<line x1="6" y1="6" x2="18" y2="18" />
				</svg>
			</button>
		</div>
	{/if}

	<div class="settings-body">
		{#key activeTab}
			<div class="settings-tab-panel">
				{#if activeTab === 'steam'}
					<BentoCard title={$i18n.t('setup.steam')} padding="md">
						<div class="card-rows">
							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-steam-id"
										>{$i18n.t('setup.steamId')}</label
									>
									<p class="setting-desc">{$i18n.t('settings.profile')}</p>
								</div>
								<input
									id="setting-steam-id"
									class="text-input mono tabular-nums"
									type="text"
									placeholder="7656119XXXXXXXXXX"
									bind:value={draft.steamId}
								/>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-steam-key"
										>{$i18n.t('setup.steamApiKey')}</label
									>
									<p class="setting-desc">{$i18n.t('settings.apiKeyNeeded')}</p>
								</div>
								<div class="secret-wrap">
									<input
										id="setting-steam-key"
										class="text-input mono"
										type={apiKeyVisible ? 'text' : 'password'}
										placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
										bind:value={draft.steamApiKey}
									/>
									<button
										type="button"
										class="icon-btn"
										onclick={() => (apiKeyVisible = !apiKeyVisible)}
										title={apiKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
										aria-label={apiKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
									>
										{#if apiKeyVisible}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path
													d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94"
												/>
												<path
													d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19"
												/>
												<line x1="1" y1="1" x2="23" y2="23" />
											</svg>
										{:else}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
												<circle cx="12" cy="12" r="3" />
											</svg>
										{/if}
									</button>
								</div>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-sgdb-key"
										>{$i18n.t('setup.sgdbApiKey')}</label
									>
									<p class="setting-desc">{$i18n.t('settings.apiKeyOptional')}</p>
								</div>
								<div class="secret-wrap">
									<input
										id="setting-sgdb-key"
										class="text-input mono"
										type={sgdbKeyVisible ? 'text' : 'password'}
										placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
										bind:value={draft.steamGridDbApiKey}
									/>
									<button
										type="button"
										class="icon-btn"
										onclick={() => (sgdbKeyVisible = !sgdbKeyVisible)}
										title={sgdbKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
										aria-label={sgdbKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
									>
										{#if sgdbKeyVisible}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path
													d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94"
												/>
												<path
													d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19"
												/>
												<line x1="1" y1="1" x2="23" y2="23" />
											</svg>
										{:else}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
												<circle cx="12" cy="12" r="3" />
											</svg>
										{/if}
									</button>
								</div>
							</div>
						</div>
					</BentoCard>

					<BentoCard title="RetroAchievements" padding="md">
						<div class="card-rows">
							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-ra-user"
										>{$i18n.t('settings.username')}</label
									>
									<p class="setting-desc">{$i18n.t('settings.raUsernameHint')}</p>
								</div>
								<input
									id="setting-ra-user"
									class="text-input"
									type="text"
									placeholder={$i18n.t('settings.usernamePlaceholder')}
									bind:value={draft.raUsername}
								/>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-ra-key"
										>{$i18n.t('settings.raApiKey')}</label
									>
									<p class="setting-desc">{$i18n.t('settings.raApiKeyDesc')}</p>
								</div>
								<div class="secret-wrap">
									<input
										id="setting-ra-key"
										class="text-input mono"
										type={raKeyVisible ? 'text' : 'password'}
										placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
										bind:value={draft.raApiKey}
									/>
									<button
										type="button"
										class="icon-btn"
										onclick={() => (raKeyVisible = !raKeyVisible)}
										title={raKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
										aria-label={raKeyVisible
											? $i18n.t('settings.apiKeyHide')
											: $i18n.t('settings.apiKeyShow')}
									>
										{#if raKeyVisible}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path
													d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94"
												/>
												<path
													d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19"
												/>
												<line x1="1" y1="1" x2="23" y2="23" />
											</svg>
										{:else}
											<svg
												width="14"
												height="14"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
												<circle cx="12" cy="12" r="3" />
											</svg>
										{/if}
									</button>
								</div>
							</div>
						</div>
					</BentoCard>
				{:else if activeTab === 'paths'}
					<BentoCard
						title={$i18n.t('settings.searchPaths')}
						subtitle={$i18n.t('settings.searchPathsDesc')}
						padding="md"
					>
						<div class="paths-list">
							{#each draft.searchPaths as path (path)}
								<div class="path-row">
									<svg
										width="14"
										height="14"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2"
										class="path-icon"
										aria-hidden="true"
									>
										<path
											d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
										/>
									</svg>
									<span class="path-text">{path}</span>
									<button
										type="button"
										class="path-remove-btn"
										onclick={() => removePath(path)}
										title={$i18n.t('button.remove')}
										aria-label={$i18n.t('button.remove')}
									>
										<svg
											width="12"
											height="12"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2.4"
											aria-hidden="true"
										>
											<line x1="18" y1="6" x2="6" y2="18" />
											<line x1="6" y1="6" x2="18" y2="18" />
										</svg>
									</button>
								</div>
							{/each}

							{#if draft.searchPaths.length === 0}
								<p class="paths-empty">{$i18n.t('settings.searchPathsEmpty')}</p>
							{/if}
						</div>

						<div class="paths-footer">
							<button type="button" class="surface-btn" onclick={addPath}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2.3"
									aria-hidden="true"
								>
									<line x1="12" y1="5" x2="12" y2="19" />
									<line x1="5" y1="12" x2="19" y2="12" />
								</svg>
								<span>{$i18n.t('settings.addFolder')}</span>
							</button>
						</div>
					</BentoCard>

					{#if defaultSearchPaths.length > 0}
						<BentoCard
							title={$i18n.t('settings.defaultPathsTitle')}
							subtitle={$i18n.t('settings.defaultPathsDesc')}
							padding="md"
						>
							{#snippet headerRight()}
								{#if hasMissingDefaultPaths}
									<button
										type="button"
										class="paths-toggle-btn"
										aria-expanded={showAllDefaultPaths}
										onclick={() => (showAllDefaultPaths = !showAllDefaultPaths)}
									>
										{showAllDefaultPaths
											? $i18n.t('settings.defaultPathsToggleHide')
											: $i18n.t('settings.defaultPathsToggleShow', {
													count: defaultSearchPaths.length
												})}
									</button>
								{/if}
							{/snippet}

							<div class="paths-list">
								{#each visibleDefaultPaths as entry (`${entry.emulator}:${entry.path}`)}
									<div class="path-row default-path-row" class:is-missing={!entry.exists}>
										<span class="emulator-pill">{entry.emulator}</span>
										<span class="path-text" title={entry.path}>{entry.path}</span>
										{#if entry.exists}
											<span class="path-status-detected">
												<span class="path-status-dot" aria-hidden="true"></span>
												<span>{$i18n.t('settings.defaultPathsDetected')}</span>
											</span>
										{/if}
									</div>
								{/each}
							</div>
						</BentoCard>
					{/if}
				{:else if activeTab === 'notifications'}
					<BentoCard
						title={$i18n.t('settings.position')}
						subtitle={$i18n.t('settings.positionDesc')}
						padding="md"
					>
						<div class="notif-grid-layout">
							<div class="position-grid">
								<div class="grid-guide vertical" aria-hidden="true"></div>
								<div class="grid-guide horizontal" aria-hidden="true"></div>
								{#each positionOptions as pos (pos.value)}
									<button
										type="button"
										class="pos-btn"
										style={pos.style}
										class:active={draft.windowPosition === pos.value}
										aria-pressed={draft.windowPosition === pos.value}
										onclick={() => setWindowPosition(pos.value)}
									>
										{$i18n.t(pos.labelKey)}
									</button>
								{/each}
							</div>

							<div class="sound-stack">
								{#each soundSlots as slot (slot.key)}
									<div class="sound-group">
										<span class="micro-label">{$i18n.t(slot.labelKey)}</span>
										<div class="sound-row">
											<select class="select-input" bind:value={draft[slot.key]}>
												{#each soundOptions as opt (opt.value)}
													<option value={opt.value}
														>{opt.labelKey ? $i18n.t(opt.labelKey) : opt.label}</option
													>
												{/each}
												{#each customSounds as cs (cs.path)}
													<option value={'custom:' + cs.path}>{cs.filename}</option>
												{/each}
											</select>
											<button
												type="button"
												class="icon-btn"
												onclick={() => handleImportSound(slot.key)}
												title={$i18n.t('settings.importSound')}
												aria-label={$i18n.t('settings.importSound')}
											>
												<svg
													width="13"
													height="13"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="2.4"
													aria-hidden="true"
												>
													<line x1="12" y1="5" x2="12" y2="19" />
													<line x1="5" y1="12" x2="19" y2="12" />
												</svg>
											</button>
											<button
												type="button"
												class="icon-btn"
												class:active={previewingSlot === slot.key &&
													previewingSound === draft[slot.key] &&
													draft[slot.key] !== 'none'}
												onclick={() => previewSound(draft[slot.key], slot.key)}
												title={previewingSlot === slot.key && previewingSound === draft[slot.key]
													? $i18n.t('settings.soundStop')
													: $i18n.t('settings.soundPlay')}
												aria-label={previewingSlot === slot.key &&
												previewingSound === draft[slot.key]
													? $i18n.t('settings.soundStop')
													: $i18n.t('settings.soundPlay')}
												disabled={draft[slot.key] === 'none'}
											>
												{#if previewingSlot === slot.key && previewingSound === draft[slot.key] && draft[slot.key] !== 'none'}
													<svg
														width="11"
														height="11"
														viewBox="0 0 24 24"
														fill="currentColor"
														aria-hidden="true"
													>
														<rect x="4" y="4" width="16" height="16" rx="2" />
													</svg>
												{:else}
													<svg
														width="11"
														height="11"
														viewBox="0 0 24 24"
														fill="currentColor"
														aria-hidden="true"
													>
														<polygon points="5,3 19,12 5,21" />
													</svg>
												{/if}
											</button>
										</div>
									</div>
								{/each}

								<div class="sound-group">
									<span class="micro-label">{$i18n.t('settings.volume')}</span>
									<div class="volume-row">
										<svg
											width="14"
											height="14"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											class="volume-icon"
											aria-hidden="true"
										>
											<path d="M11 5L6 9H2v6h4l5 4V5zM15.54 8.46a5 5 0 0 1 0 7.07" />
										</svg>
										<input
											type="range"
											min="0"
											max="1"
											step="0.05"
											bind:value={draft.notificationVolume}
											class="volume-slider"
											style="--volume-pct: {draft.notificationVolume * 100}%"
											aria-label={$i18n.t('settings.volume')}
										/>
										<span class="volume-value tabular-nums">
											{Math.round(draft.notificationVolume * 100)}%
										</span>
									</div>
								</div>

								<div class="sound-group">
									<span class="micro-label">{$i18n.t('settings.test')}</span>
									<div class="btn-group">
										<button type="button" class="surface-btn" onclick={testNotification}>
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9" />
												<path d="M13.73 21a2 2 0 0 1-3.46 0" />
											</svg>
											<span>{$i18n.t('settings.testNotif')}</span>
										</button>
										<button type="button" class="surface-btn" onclick={testProgressNotification}>
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path
													d="M12 2v4m0 12v4M4.93 4.93l2.83 2.83m8.48 8.48l2.83 2.83M2 12h4m12 0h4M4.93 19.07l2.83-2.83m8.48-8.48l2.83-2.83"
												/>
											</svg>
											<span>{$i18n.t('settings.testProgressNotif')}</span>
										</button>
									</div>
								</div>
							</div>
						</div>
					</BentoCard>

					<BentoCard
						title={$i18n.t('settings.notifStyle')}
						subtitle={$i18n.t('settings.notifStyleDesc')}
						padding="md"
					>
						<div class="notif-style-body">
							<FilterPills
								items={notifStyleItems}
								activeId={draft.notif_style}
								onchange={handleNotifStyleChange}
								size="sm"
								ariaLabel={$i18n.t('settings.notifStyle')}
							/>

							<div class="notif-preview-box">
								<div class="notif-preview-toolbar">
									<span class="micro-label">{$i18n.t('settings.notifPreview')}</span>
									<FilterPills
										items={previewKindItems}
										activeId={previewKind}
										onchange={handlePreviewKindChange}
										size="sm"
										ariaLabel={$i18n.t('settings.notifPreview')}
									/>
								</div>
								<div class="notif-preview-stage" style={previewStageStyle}>
									<AchievementNotif
										achievement={previewAchievement}
										visible={true}
										notifStyle={draft.notif_style}
										preview={true}
									/>
								</div>
							</div>
						</div>
					</BentoCard>
				{:else if activeTab === 'behavior'}
					<BentoCard title={$i18n.t('settings.behavior')} padding="md">
						<div class="card-rows">
							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.launchOnStartup')}</span>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.launchOnStartup} />
									<span class="slider"></span>
								</label>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.startMinimized')}</span>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.startMinimized} />
									<span class="slider"></span>
								</label>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.minimizeToTray')}</span>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.minimizeToTray} />
									<span class="slider"></span>
								</label>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.discordRpc')}</span>
									<p class="setting-desc">{$i18n.t('settings.discordRpcDesc')}</p>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.discordRpc} />
									<span class="slider"></span>
								</label>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.replayBuffer')}</span>
									<p class="setting-desc">{$i18n.t('settings.replayBufferDesc')}</p>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.replayBuffer} />
									<span class="slider"></span>
								</label>
							</div>
						</div>
					</BentoCard>

					<BentoCard padding="md">
						<div class="card-rows">
							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.hudShortcut')}</span>
									<p class="setting-desc">{$i18n.t('settings.hudShortcutDesc')}</p>
								</div>
								<div class="shortcut-record-wrap" class:is-recording={isRecordingHudShortcut}>
									<div class="shortcut-display" class:recording={isRecordingHudShortcut}>
										{#if isRecordingHudShortcut}
											<span class="recording-dot" aria-hidden="true"></span>
											<span class="recording-label">{$i18n.t('setup.recordShortcut')}</span>
										{/if}
										{#if draft.hudShortcut}
											<span class="keycap-group">
												{#each draft.hudShortcut.split('+').filter(Boolean) as key, idx (idx)}
													{#if idx > 0}<span class="key-sep">+</span>{/if}
													<kbd class="keycap">{key}</kbd>
												{/each}
											</span>
										{/if}
									</div>
									<button
										type="button"
										class="record-btn"
										class:is-recording={isRecordingHudShortcut}
										onclick={() => {
											isRecordingShortcut = false;
											isRecordingHudShortcut = !isRecordingHudShortcut;
										}}
										title={$i18n.t(
											isRecordingHudShortcut ? 'settings.shortcutSave' : 'settings.shortcutEdit'
										)}
										aria-label={$i18n.t(
											isRecordingHudShortcut ? 'settings.shortcutSave' : 'settings.shortcutEdit'
										)}
									>
										{#if isRecordingHudShortcut}
											<svg
												width="12"
												height="12"
												viewBox="0 0 24 24"
												fill="currentColor"
												aria-hidden="true"
											>
												<rect x="6" y="6" width="12" height="12" rx="2" />
											</svg>
										{:else}
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
												<path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
											</svg>
										{/if}
									</button>
								</div>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.screenshotShortcut')}</span>
									<p class="setting-desc">{$i18n.t('settings.screenshotShortcutDesc')}</p>
								</div>
								<div class="shortcut-record-wrap" class:is-recording={isRecordingShortcut}>
									<div class="shortcut-display" class:recording={isRecordingShortcut}>
										{#if isRecordingShortcut}
											<span class="recording-dot" aria-hidden="true"></span>
											<span class="recording-label">{$i18n.t('setup.recordShortcut')}</span>
										{/if}
										{#if draft.screenshotShortcut}
											<span class="keycap-group">
												{#each draft.screenshotShortcut
													.split('+')
													.filter(Boolean) as key, idx (idx)}
													{#if idx > 0}<span class="key-sep">+</span>{/if}
													<kbd class="keycap">{key}</kbd>
												{/each}
											</span>
										{/if}
									</div>
									<button
										type="button"
										class="record-btn"
										class:is-recording={isRecordingShortcut}
										onclick={() => {
											isRecordingHudShortcut = false;
											isRecordingShortcut = !isRecordingShortcut;
										}}
										title={$i18n.t(
											isRecordingShortcut ? 'settings.shortcutSave' : 'settings.shortcutEdit'
										)}
										aria-label={$i18n.t(
											isRecordingShortcut ? 'settings.shortcutSave' : 'settings.shortcutEdit'
										)}
									>
										{#if isRecordingShortcut}
											<svg
												width="12"
												height="12"
												viewBox="0 0 24 24"
												fill="currentColor"
												aria-hidden="true"
											>
												<rect x="6" y="6" width="12" height="12" rx="2" />
											</svg>
										{:else}
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												aria-hidden="true"
											>
												<path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" />
												<path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z" />
											</svg>
										{/if}
									</button>
								</div>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('settings.testCaptureTitle')}</span>
									<p class="setting-desc">{$i18n.t('settings.screenshotTestDesc')}</p>
								</div>
								<button type="button" class="surface-btn" onclick={handleTestManualScreenshot}>
									<svg
										width="14"
										height="14"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2"
										aria-hidden="true"
									>
										<path
											d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"
										/>
										<circle cx="12" cy="13" r="4" />
									</svg>
									<span>{$i18n.t('settings.takeScreenshot')}</span>
								</button>
							</div>
						</div>
					</BentoCard>

					<BentoCard title={$i18n.t('update.section')} padding="md">
						<div class="update-card-content">
							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('update.currentVersion')}</span>
									<p
										class="setting-desc tabular-nums"
										class:is-update-available={$updateState.status === 'available'}
										class:is-update-error={$updateState.status === 'error'}
									>
										{#if $updateState.status === 'checking'}
											{$i18n.t('update.checking')}
										{:else if $updateState.status === 'up-to-date'}
											{appVersion
												? `v${appVersion} · ${$i18n.t('update.upToDate')}`
												: $i18n.t('update.upToDate')}
										{:else if $updateState.status === 'available'}
											{$i18n.t('update.available', { version: $updateState.version ?? '' })}
										{:else if $updateState.status === 'downloading'}
											{$updateState.progress !== null
												? `${$i18n.t('update.downloading')} ${Math.round(Math.max(0, Math.min(100, $updateState.progress)))}%`
												: $i18n.t('update.downloading')}
										{:else if $updateState.status === 'ready'}
											{$i18n.t('update.ready')}
										{:else if $updateState.status === 'error'}
											{$i18n.t('update.error')}
										{:else if appVersion}
											v{appVersion}
										{:else}
											—
										{/if}
									</p>
								</div>
								{#if $updateState.status === 'available'}
									<button type="button" class="update-primary-btn" onclick={installUpdate}>
										<svg
											width="14"
											height="14"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2.2"
											stroke-linecap="round"
											stroke-linejoin="round"
											aria-hidden="true"
										>
											<path d="M12 3v12" />
											<polyline points="7 10 12 15 17 10" />
											<path d="M5 20h14" />
										</svg>
										<span>{$i18n.t('update.updateNow')}</span>
									</button>
								{:else if $updateState.status === 'error'}
									<button type="button" class="surface-btn" onclick={retryUpdate}>
										<svg
											width="14"
											height="14"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											aria-hidden="true"
										>
											<path d="M21 12a9 9 0 1 1-3-6.7" />
											<polyline points="21 3 21 9 15 9" />
										</svg>
										<span>{$i18n.t('update.retry')}</span>
									</button>
								{:else}
									<button
										type="button"
										class="surface-btn"
										class:is-spinning={$updateState.status === 'checking' ||
											$updateState.status === 'downloading'}
										disabled={$updateState.status === 'checking' ||
											$updateState.status === 'downloading' ||
											$updateState.status === 'ready'}
										onclick={() => checkForUpdates(false)}
									>
										<svg
											class="update-spin-icon"
											width="14"
											height="14"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											aria-hidden="true"
										>
											<path d="M21 12a9 9 0 1 1-3-6.7" />
											<polyline points="21 3 21 9 15 9" />
										</svg>
										<span>{$i18n.t('update.checkForUpdates')}</span>
									</button>
								{/if}
							</div>

							{#if $updateState.status === 'downloading' || $updateState.status === 'ready'}
								{@const isIndeterminate =
									$updateState.status === 'downloading' && $updateState.progress === null}
								{@const progressPct =
									$updateState.status === 'ready'
										? 100
										: Math.max(0, Math.min(100, $updateState.progress ?? 0))}
								<div
									class="settings-update-progress"
									role="progressbar"
									aria-valuemin={0}
									aria-valuemax={100}
									aria-valuenow={isIndeterminate ? undefined : Math.round(progressPct)}
								>
									<div
										class="settings-update-progress-fill"
										class:indeterminate={isIndeterminate}
										class:is-ready={$updateState.status === 'ready'}
										style:width={isIndeterminate ? undefined : `${progressPct}%`}
									></div>
								</div>
							{/if}
						</div>
					</BentoCard>
				{:else if activeTab === 'appearance'}
					<BentoCard title={$i18n.t('settings.appearance')} padding="md">
						<div class="card-rows">
							<div class="setting-row">
								<div class="setting-info">
									<label class="setting-name" for="setting-language">
										{$i18n.t('settings.languageInterface')}
									</label>
									<p class="setting-desc">{$i18n.t('settings.languageDesc')}</p>
								</div>
								<select
									id="setting-language"
									class="select-input lang-select"
									bind:value={draft.language}
								>
									{#each languageOptions as option (option.value)}
										<option value={option.value}>{option.label}</option>
									{/each}
								</select>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('setup.theme')}</span>
								</div>
								<FilterPills
									items={themeOptions}
									activeId={draft.theme}
									onchange={handleThemeChange}
									size="sm"
									ariaLabel={$i18n.t('setup.theme')}
								/>
							</div>

							<div class="setting-row">
								<div class="setting-info">
									<span class="setting-name">{$i18n.t('setup.dynamicTheme')}</span>
									<p class="setting-desc">{$i18n.t('setup.dynamicThemeDesc')}</p>
								</div>
								<label class="toggle-switch">
									<input type="checkbox" bind:checked={draft.dynamicTheme} />
									<span class="slider"></span>
								</label>
							</div>
						</div>
					</BentoCard>

					<BentoCard
						title={$i18n.t('setup.accent')}
						subtitle={$i18n.t('settings.accentDesc')}
						padding="md"
					>
						<div class="accent-layout">
							<div class="accent-swatches">
								{#each accentPresets as preset (preset.value)}
									{@const isMonochrome = preset.value === '#ffffff'}
									<button
										type="button"
										class="accent-swatch"
										class:is-monochrome={isMonochrome}
										class:active={isMonochrome
											? !draft.accentColor.trim() ||
												draft.accentColor.toLowerCase() === '#ffffff' ||
												draft.accentColor.toLowerCase() === '#18181b'
											: draft.accentColor.toLowerCase() === preset.value.toLowerCase()}
										style="background: {isMonochrome
											? 'linear-gradient(135deg, #ffffff 49.5%, #18181b 50.5%)'
											: preset.value}"
										onclick={() => (draft.accentColor = preset.value)}
										title={$i18n.t(preset.labelKey)}
										aria-label={$i18n.t(preset.labelKey)}
									></button>
								{/each}
							</div>

							<div class="custom-color-wrap">
								<input
									type="color"
									class="color-picker"
									bind:value={draft.accentColor}
									title={$i18n.t('settings.customColor')}
									aria-label={$i18n.t('settings.customColor')}
								/>
								<span class="color-hex tabular-nums">{draft.accentColor}</span>
							</div>
						</div>

						<div
							class="accent-preview"
							style="--preview-accent: {previewAccent.accent}; --preview-accent-text: {previewAccent.text}"
						>
							<div class="preview-pill"></div>
							<span class="preview-badge tabular-nums">
								{rarityLabelByIndex($i18n.language, 1)} · 2.4%
							</span>
							<div class="preview-bar-track">
								<div class="preview-bar-fill"></div>
							</div>
							<span class="preview-label">{$i18n.t('settings.preview')}</span>
						</div>
					</BentoCard>
				{:else if activeTab === 'backup'}
					<BentoCard
						title={$i18n.t('settings.profileManagement')}
						subtitle={$i18n.t('settings.profilesDesc')}
						padding="md"
					>
						<div class="btn-group">
							<button type="button" class="surface-btn" onclick={handleExport}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
									<polyline points="7 10 12 15 17 10" />
									<line x1="12" y1="15" x2="12" y2="3" />
								</svg>
								<span>{$i18n.t('game.exportJson')}</span>
							</button>

							<button type="button" class="surface-btn" onclick={handleExportPdf}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
									<polyline points="14 2 14 8 20 8" />
									<line x1="16" y1="13" x2="8" y2="13" />
									<line x1="16" y1="17" x2="8" y2="17" />
									<polyline points="10 9 9 9 8 9" />
								</svg>
								<span>{$i18n.t('game.exportPdf')}</span>
							</button>

							<button type="button" class="surface-btn" onclick={handleOpenProfilesFolder}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path
										d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
									/>
								</svg>
								<span>{$i18n.t('settings.exportsFolder')}</span>
							</button>
						</div>
					</BentoCard>

					<BentoCard
						title={$i18n.t('settings.backupSection')}
						subtitle={$i18n.t('settings.backupDesc')}
						padding="md"
					>
						<div class="btn-group">
							<button type="button" class="surface-btn" onclick={handleCreateBackup}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2"
									aria-hidden="true"
								>
									<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
									<polyline points="7 10 12 15 17 10" />
									<line x1="12" y1="15" x2="12" y2="3" />
								</svg>
								<span>{$i18n.t('settings.backupCreate')}</span>
							</button>

							<button type="button" class="surface-btn" onclick={handleRestoreBackup}>
								<svg
									width="14"
									height="14"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2"
									aria-hidden="true"
								>
									<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
									<polyline points="17 8 12 3 7 8" />
									<line x1="12" y1="3" x2="12" y2="15" />
								</svg>
								<span>{$i18n.t('settings.backupRestore')}</span>
							</button>
						</div>
					</BentoCard>
				{/if}
			</div>
		{/key}
	</div>

	<footer class="settings-footer">
		<button type="button" class="save-cta" onclick={save} disabled={isSaving}>
			{isSaving ? $i18n.t('setup.saving') : $i18n.t('setup.save')}
		</button>
	</footer>
</div>

<style>
	.settings-shell {
		height: 100%;
		display: flex;
		flex-direction: column;
		overflow: hidden;
		background: var(--bg-base);
		color: var(--text-primary);
	}

	/* ── Header ── */
	.settings-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		padding: 24px 28px 16px;
		flex-shrink: 0;
	}

	.settings-title {
		font-size: 26px;
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--text-primary);
		margin: 0;
	}

	.close-btn {
		width: 34px;
		height: 34px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.close-btn:hover:not(:disabled) {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.close-btn:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}

	/* ── Category Tabs ── */
	.settings-tabs {
		padding: 2px 28px 16px;
		border-bottom: 1px solid var(--border-subtle);
		overflow: visible;
		flex-shrink: 0;
	}

	/* ── Notices & Errors ── */
	.banner {
		margin: 14px 28px 0;
		padding: 10px 14px;
		border-radius: var(--radius-md);
		font-size: 12.5px;
		font-weight: 500;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-shrink: 0;
		animation: banner-enter 200ms var(--ease-out) backwards;
	}

	@keyframes banner-enter {
		from {
			opacity: 0;
			transform: translateY(-6px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.banner-error {
		border: 1px solid color-mix(in srgb, var(--status-err) 35%, transparent);
		background: color-mix(in srgb, var(--status-err) 10%, transparent);
		color: var(--status-err);
	}

	.banner-success {
		border: 1px solid color-mix(in srgb, var(--status-ok) 35%, transparent);
		background: color-mix(in srgb, var(--status-ok) 10%, transparent);
		color: var(--status-ok);
	}

	.banner-info {
		border: 1px solid var(--border-hover);
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.banner-text {
		flex: 1;
		min-width: 0;
		word-break: break-word;
	}

	.banner-close {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: currentColor;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		opacity: 0.75;
		flex-shrink: 0;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out);
	}

	.banner-close:hover {
		opacity: 1;
		background: var(--surface-hover);
	}

	/* ── Body ── */
	.settings-body {
		flex: 1;
		min-height: 0;
		overflow-y: auto;
		padding: 20px 28px 32px;
		display: flex;
		flex-direction: column;
		gap: 16px;
	}

	.settings-tab-panel {
		display: flex;
		flex-direction: column;
		gap: 16px;
		animation: tab-enter var(--dur-med) var(--ease-out) backwards;
	}

	@keyframes tab-enter {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.card-rows {
		display: flex;
		flex-direction: column;
	}

	.setting-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 20px;
		padding: 12px 0;
	}

	.card-rows > .setting-row:first-child {
		padding-top: 0;
	}

	.card-rows > .setting-row:last-child {
		padding-bottom: 0;
	}

	.card-rows > .setting-row + .setting-row {
		border-top: 1px solid var(--border-subtle);
	}

	.setting-info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.setting-name {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.setting-desc {
		font-size: 12px;
		line-height: 1.4;
		color: var(--text-muted);
		margin: 0;
	}

	.micro-label {
		font-size: 11px;
		font-weight: 600;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	/* ── Inputs & Selects ── */
	.secret-wrap {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-shrink: 0;
	}

	.text-input {
		width: 268px;
		height: 36px;
		padding: 0 12px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		outline: none;
		transition: border-color 0.16s var(--ease-out);
	}

	.text-input.mono {
		font-family: ui-monospace, 'SFMono-Regular', Menlo, Monaco, Consolas, monospace;
		font-size: 12.5px;
	}

	.text-input::placeholder {
		color: var(--text-muted);
		font-family: inherit;
	}

	.text-input:focus {
		border-color: var(--accent-border);
	}

	.select-input {
		flex: 1;
		min-width: 0;
		height: 36px;
		padding: 0 30px 0 12px;
		border-radius: 10px;
		background-color: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		cursor: pointer;
		outline: none;
		appearance: none;
		-webkit-appearance: none;
		background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='12' height='12' fill='none' stroke='%2371717a' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'%3E%3Cpath d='m3 4.5 3 3 3-3'/%3E%3C/svg%3E");
		background-repeat: no-repeat;
		background-position: right 10px center;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.select-input:focus {
		border-color: var(--accent-border);
	}

	.select-input option {
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.lang-select {
		flex: 0 0 auto;
		width: 200px;
	}

	/* ── Buttons ── */
	.icon-btn {
		width: 36px;
		height: 36px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.icon-btn:hover:not(:disabled) {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.icon-btn.active {
		background: var(--active-bg);
		border-color: var(--active-bg);
		color: var(--active-text);
	}

	.icon-btn:disabled {
		opacity: 0.35;
		cursor: not-allowed;
	}

	.surface-btn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 36px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out);
	}

	.surface-btn:hover:not(:disabled) {
		background: var(--surface-hover);
		border-color: var(--border-hover);
	}

	.surface-btn:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}

	.btn-group {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}

	/* ── Monochrome Toggle Switch ── */
	.toggle-switch {
		position: relative;
		display: inline-block;
		width: 42px;
		height: 24px;
		flex-shrink: 0;
		cursor: pointer;
	}

	.toggle-switch input {
		opacity: 0;
		width: 0;
		height: 0;
		position: absolute;
	}

	.slider {
		position: absolute;
		inset: 0;
		cursor: pointer;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-pill);
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.toggle-switch:hover .slider {
		border-color: var(--border-hover);
	}

	.slider::before {
		content: '';
		position: absolute;
		width: 16px;
		height: 16px;
		left: 3px;
		top: 3px;
		border-radius: 50%;
		background: var(--text-muted);
		transition:
			transform 200ms var(--ease-spring),
			background var(--dur-fast) var(--ease-out);
	}

	.toggle-switch input:checked + .slider {
		background: var(--active-bg);
		border-color: var(--active-bg);
		box-shadow: 0 2px 10px var(--accent-glow);
	}

	.toggle-switch input:checked + .slider::before {
		transform: translateX(18px);
		background: var(--active-text);
	}

	.toggle-switch input:focus-visible + .slider {
		outline: 1.5px solid color-mix(in srgb, var(--accent) 65%, transparent);
		outline-offset: 2px;
	}

	/* ── Search Paths ── */
	.paths-list {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.path-row {
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 9px 12px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
	}

	.path-icon {
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.path-text {
		flex: 1;
		min-width: 0;
		font-size: 12.5px;
		font-family: ui-monospace, 'SFMono-Regular', Menlo, Monaco, Consolas, monospace;
		color: var(--text-secondary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.path-remove-btn {
		width: 24px;
		height: 24px;
		border-radius: 6px;
		border: none;
		background: transparent;
		color: var(--text-muted);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.15s var(--ease-out),
			color 0.15s var(--ease-out);
	}

	.path-remove-btn:hover {
		background: color-mix(in srgb, var(--status-err) 14%, transparent);
		color: var(--status-err);
	}

	.paths-empty {
		font-size: 12.5px;
		color: var(--text-muted);
		padding: 12px 14px;
		border-radius: 10px;
		background: var(--bg-base);
		border: 1px dashed var(--border-subtle);
		margin: 0;
	}

	.paths-footer {
		margin-top: 14px;
		display: flex;
	}

	.default-path-row.is-missing {
		opacity: 0.66;
	}

	.emulator-pill {
		font-size: 10.5px;
		font-weight: 600;
		letter-spacing: 0.02em;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		flex-shrink: 0;
		white-space: nowrap;
	}

	.path-status-detected {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 11px;
		font-weight: 500;
		color: var(--status-ok);
		flex-shrink: 0;
		white-space: nowrap;
	}

	.path-status-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--status-ok);
		flex-shrink: 0;
	}

	.paths-toggle-btn {
		height: 28px;
		padding: 0 11px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	.paths-toggle-btn:hover {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	/* ── Notifications Grid & Sounds ── */
	.notif-grid-layout {
		display: grid;
		grid-template-columns: 272px minmax(0, 1fr);
		gap: 24px;
		align-items: start;
	}

	.position-grid {
		position: relative;
		width: 100%;
		aspect-ratio: 16 / 10;
		min-height: 164px;
		padding: 10px;
		border-radius: 14px;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		grid-template-rows: repeat(3, 1fr);
		gap: 6px;
	}

	.grid-guide {
		position: absolute;
		background: var(--border-subtle);
		pointer-events: none;
	}

	.grid-guide.vertical {
		top: 12px;
		bottom: 12px;
		left: 50%;
		width: 1px;
		transform: translateX(-50%);
	}

	.grid-guide.horizontal {
		left: 12px;
		right: 12px;
		top: 50%;
		height: 1px;
		transform: translateY(-50%);
	}

	.pos-btn {
		position: relative;
		z-index: 1;
		width: 100%;
		height: 100%;
		min-width: 0;
		padding: 6px 5px;
		border-radius: 9px;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 10.5px;
		font-weight: 500;
		line-height: 1.2;
		display: flex;
		align-items: center;
		justify-content: center;
		text-align: center;
		overflow-wrap: break-word;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			box-shadow 0.16s var(--ease-out);
	}

	.pos-btn:hover:not(.active) {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.pos-btn.active {
		background: var(--active-bg);
		border-color: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
		box-shadow: 0 2px 10px var(--accent-glow);
	}

	.sound-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
		min-width: 0;
	}

	.sound-group {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.sound-row {
		display: flex;
		align-items: center;
		gap: 6px;
	}

	/* ── Volume Slider ── */
	.volume-row {
		display: flex;
		align-items: center;
		gap: 12px;
		height: 36px;
		padding: 0 12px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
	}

	.volume-icon {
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.volume-slider {
		flex: 1;
		min-width: 0;
		appearance: none;
		-webkit-appearance: none;
		height: 4px;
		background: transparent;
		border-radius: var(--radius-pill);
		outline: none;
		cursor: pointer;
	}

	.volume-slider:focus-visible {
		outline: 1.5px solid color-mix(in srgb, var(--accent) 65%, transparent);
		outline-offset: 6px;
	}

	.volume-slider::-webkit-slider-runnable-track {
		height: 4px;
		border-radius: var(--radius-pill);
		background: linear-gradient(
			to right,
			var(--active-bg) 0%,
			var(--active-bg) var(--volume-pct),
			var(--border-hover) var(--volume-pct),
			var(--border-hover) 100%
		);
	}

	.volume-slider::-webkit-slider-thumb {
		appearance: none;
		-webkit-appearance: none;
		width: 14px;
		height: 14px;
		margin-top: -5px;
		border-radius: 50%;
		background: var(--active-bg);
		border: 2px solid var(--bg-surface-elevated);
		box-shadow: 0 0 0 1px var(--border-hover);
		cursor: pointer;
		transition: transform 0.12s var(--ease-out);
	}

	.volume-slider::-webkit-slider-thumb:hover {
		transform: scale(1.15);
	}

	.volume-slider::-moz-range-track {
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--border-hover);
	}

	.volume-slider::-moz-range-progress {
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
	}

	.volume-slider::-moz-range-thumb {
		width: 14px;
		height: 14px;
		border-radius: 50%;
		background: var(--active-bg);
		border: 2px solid var(--bg-surface-elevated);
		box-shadow: 0 0 0 1px var(--border-hover);
		cursor: pointer;
	}

	.volume-value {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
		min-width: 34px;
		text-align: right;
	}

	/* ── Notification Style & Live Preview ── */
	.notif-style-body {
		display: flex;
		flex-direction: column;
		gap: 14px;
	}

	.notif-preview-box {
		border-radius: 14px;
		border: 1px solid var(--border-subtle);
		background:
			radial-gradient(
				circle at 50% 0%,
				color-mix(in srgb, var(--text-primary) 5%, transparent),
				transparent 70%
			),
			var(--bg-base);
		padding: 16px 18px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		overflow: visible;
	}

	.notif-preview-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.notif-preview-stage {
		display: flex;
		justify-content: center;
		align-items: center;
		min-height: 140px;
		padding: 20px 16px;
		width: 100%;
		overflow: visible;
	}

	/* ── Shortcut Recorder ── */
	.shortcut-record-wrap {
		display: inline-flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px;
		max-width: 100%;
		padding: 5px 6px 5px 12px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		transition: border-color 0.16s var(--ease-out);
		flex-shrink: 0;
	}

	.shortcut-record-wrap.is-recording {
		border-color: color-mix(in srgb, var(--status-err) 70%, transparent);
		animation: pulse-border 1.5s infinite;
	}

	.shortcut-display {
		min-width: 72px;
		min-height: 24px;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.shortcut-display.recording {
		color: var(--status-err);
	}

	.recording-dot {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--status-err);
		animation: pulse-dot 1.2s ease-in-out infinite;
		flex-shrink: 0;
	}

	.recording-label {
		font-size: 11px;
		font-weight: 600;
		color: var(--status-err);
		white-space: nowrap;
	}

	.keycap-group {
		display: inline-flex;
		align-items: center;
		gap: 4px;
	}

	.keycap {
		background: var(--bg-surface);
		border: 1px solid var(--border-hover);
		border-bottom-width: 2px;
		border-radius: 6px;
		padding: 2px 7px;
		font-family: inherit;
		font-size: 11px;
		font-weight: 600;
		font-variant-numeric: tabular-nums;
		line-height: 1.3;
		color: var(--text-primary);
	}

	.key-sep {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.record-btn {
		width: 28px;
		height: 28px;
		border-radius: 8px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.record-btn:hover {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.record-btn.is-recording {
		background: var(--status-err);
		border-color: var(--status-err);
		color: #ffffff;
	}

	@keyframes pulse-border {
		0%,
		100% {
			border-color: color-mix(in srgb, var(--status-err) 85%, transparent);
		}
		50% {
			border-color: color-mix(in srgb, var(--status-err) 35%, transparent);
		}
	}

	@keyframes pulse-dot {
		0%,
		100% {
			opacity: 1;
			transform: scale(1);
		}
		50% {
			opacity: 0.45;
			transform: scale(0.8);
		}
	}

	/* ── Accent Swatches & Preview (Notifications / Overlays) ── */
	.accent-layout {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
	}

	.accent-swatches {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-wrap: wrap;
		padding: 5px 4px;
		margin: -5px -4px;
	}

	.accent-swatch {
		width: 26px;
		height: 26px;
		border-radius: 50%;
		border: none;
		padding: 0;
		box-shadow: inset 0 0 0 1px rgba(128, 128, 128, 0.36);
		cursor: pointer;
		transition:
			transform var(--dur-fast) var(--ease-spring),
			box-shadow var(--dur-fast) var(--ease-out);
		flex-shrink: 0;
	}

	.accent-swatch.is-monochrome {
		box-shadow: inset 0 0 0 1px rgba(128, 128, 128, 0.45);
	}

	.accent-swatch:hover {
		transform: scale(1.1);
	}

	.accent-swatch.active {
		box-shadow:
			inset 0 0 0 1px rgba(128, 128, 128, 0.36),
			0 0 0 2px var(--bg-surface),
			0 0 0 3.5px var(--text-primary);
		transform: scale(1.04);
	}

	.custom-color-wrap {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		padding: 4px 10px 4px 6px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.custom-color-wrap:hover {
		border-color: var(--border-hover);
	}

	.color-picker {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: 1px solid color-mix(in srgb, var(--text-primary) 22%, transparent);
		background: transparent;
		cursor: pointer;
		padding: 0;
		overflow: hidden;
		flex-shrink: 0;
	}

	.color-picker::-webkit-color-swatch-wrapper {
		padding: 0;
	}

	.color-picker::-webkit-color-swatch {
		border: none;
		border-radius: 50%;
	}

	.color-picker::-moz-color-swatch {
		border: none;
		border-radius: 50%;
	}

	.color-hex {
		font-size: 12px;
		font-family: ui-monospace, 'SFMono-Regular', Menlo, Monaco, Consolas, monospace;
		color: var(--text-secondary);
		min-width: 58px;
	}

	.accent-preview {
		margin-top: 14px;
		padding: 12px 14px;
		border-radius: 10px;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.preview-pill {
		width: 3px;
		height: 22px;
		border-radius: 2px;
		background: var(--preview-accent, var(--accent));
		flex-shrink: 0;
		transition: background var(--dur-fast) var(--ease-out);
	}

	.preview-badge {
		font-size: 10.5px;
		font-weight: 600;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--preview-accent, var(--accent)) 16%, transparent);
		border: 1px solid color-mix(in srgb, var(--preview-accent, var(--accent)) 35%, transparent);
		color: var(--preview-accent, var(--accent));
		text-transform: uppercase;
		letter-spacing: 0.04em;
		flex-shrink: 0;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	.preview-bar-track {
		flex: 1;
		height: 4px;
		background: var(--bg-surface-elevated);
		border-radius: var(--radius-pill);
		overflow: hidden;
	}

	.preview-bar-fill {
		width: 38%;
		height: 100%;
		background: var(--preview-accent, var(--accent));
		border-radius: var(--radius-pill);
		transition: background var(--dur-fast) var(--ease-out);
	}

	.preview-label {
		font-size: 10.5px;
		font-weight: 600;
		padding: 3px 10px;
		border-radius: var(--radius-pill);
		background: var(--preview-accent, var(--accent));
		color: var(--preview-accent-text, var(--accent-text));
		flex-shrink: 0;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	/* ── Sticky Footer ── */
	.settings-footer {
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: flex-end;
		padding: 14px 28px;
		border-top: 1px solid var(--border-subtle);
		background: var(--bg-base);
	}

	.save-cta {
		height: 38px;
		padding: 0 24px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13.5px;
		font-weight: 600;
		cursor: pointer;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.save-cta:hover:not(:disabled) {
		opacity: 0.92;
		transform: translateY(-1px);
		box-shadow: 0 4px 14px var(--accent-glow);
	}

	.save-cta:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	@media (max-width: 720px) {
		.notif-grid-layout {
			grid-template-columns: 1fr;
		}

		.position-grid {
			max-width: 272px;
		}

		.setting-row {
			flex-direction: column;
			align-items: flex-start;
		}

		.text-input,
		.lang-select {
			width: 100%;
		}

		.secret-wrap {
			width: 100%;
		}

		.secret-wrap .text-input {
			flex: 1;
			width: auto;
		}
	}

	.update-card-content {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.setting-desc.is-update-available {
		color: var(--accent);
		font-weight: 500;
	}

	.setting-desc.is-update-error {
		color: var(--status-err);
	}

	.update-primary-btn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 36px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		flex-shrink: 0;
		transition:
			opacity 0.16s var(--ease-out),
			transform 0.16s var(--ease-out),
			box-shadow 0.16s var(--ease-out);
	}

	.update-primary-btn:hover {
		opacity: 0.92;
		transform: translateY(-1px);
		box-shadow: 0 4px 14px var(--accent-glow);
	}

	.surface-btn.is-spinning .update-spin-icon {
		animation: update-spin 0.9s linear infinite;
	}

	@keyframes update-spin {
		from {
			transform: rotate(0deg);
		}
		to {
			transform: rotate(360deg);
		}
	}

	.settings-update-progress {
		position: relative;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.settings-update-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.settings-update-progress-fill.is-ready {
		background: var(--status-ok);
	}

	.settings-update-progress-fill.indeterminate {
		position: absolute;
		top: 0;
		left: 0;
		width: 38%;
		animation: settings-update-indeterminate 1.4s var(--ease-out) infinite;
	}

	@keyframes settings-update-indeterminate {
		0% {
			transform: translateX(-110%);
		}
		100% {
			transform: translateX(300%);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.banner,
		.settings-tab-panel,
		.shortcut-record-wrap.is-recording,
		.recording-dot,
		.surface-btn.is-spinning .update-spin-icon,
		.settings-update-progress-fill.indeterminate {
			animation: none;
		}

		.settings-update-progress-fill.indeterminate {
			width: 100%;
			opacity: 0.6;
			transform: none;
		}

		.accent-swatch:hover,
		.accent-swatch.active,
		.save-cta:hover:not(:disabled),
		.update-primary-btn:hover,
		.volume-slider::-webkit-slider-thumb:hover {
			transform: none;
		}
	}
</style>
