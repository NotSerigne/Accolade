<script lang="ts">
	// src/lib/GamePage.svelte
	import { onMount, tick } from 'svelte';
	import { get } from 'svelte/store';
	import { listen } from '@tauri-apps/api/event';
	import { invoke } from '@tauri-apps/api/core';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { open } from '@tauri-apps/plugin-shell';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';
	import {
		loadAchievements,
		computeGameProgress,
		computeRemainingCompletionistHours,
		formatPlaytime,
		formatRemainingTimeHours,
		ACHIEVEMENT_TAG_KEYS,
		normalizeAchievementTags,
		type AchievementTagKey,
		type Game,
		type Achievement,
		type HltbData,
		games
	} from '$lib/stores/Games.js';
	import { getGamePlatformLabel } from '$lib/stores/customArtwork.js';
	import { searchQuery, achievementJumpIntent, settingsOpen } from '$lib/stores/ui.js';
	import { runningGame } from '$lib/stores/runningGame.js';
	import { i18n } from '$lib/stores/i18n.js';
	import {
		addGameTag,
		removeGameTag,
		toggleGameFavorite,
		exportGame,
		openProfilesFolder,
		exportSummaryPdf,
		selectedGameId
	} from '$lib/stores/selectedGame.js';
	import {
		hltbCache,
		fetchHltbForGame,
		setHltbEntry,
		pinnedAchievementsCache,
		ensureGamePinned,
		togglePinnedCached,
		initPinnedListener
	} from '$lib/stores/dataCache.js';
	import type { Component } from 'svelte';
	import HeroBanner from '$lib/components/HeroBanner.svelte';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import AchievementRow from '$lib/components/AchievementRow.svelte';

	interface GameProgressMapProps {
		mapAchievements: Achievement[];
		unlockedCount: number;
		totalCount: number;
		revealed: boolean;
		onSelectAchievement: (key: string) => void;
	}

	let { game }: { game: Game | null } = $props();

	const TAG_I18N_KEYS: Record<
		AchievementTagKey,
		'game.tag.missable' | 'game.tag.multi' | 'game.tag.ngplus' | 'game.tag.buggy'
	> = {
		missable: 'game.tag.missable',
		multi: 'game.tag.multi',
		ngplus: 'game.tag.ngplus',
		buggy: 'game.tag.buggy'
	};

	let tagLabels = $derived<Record<AchievementTagKey, string>>({
		missable: $i18n.t(TAG_I18N_KEYS.missable),
		multi: $i18n.t(TAG_I18N_KEYS.multi),
		ngplus: $i18n.t(TAG_I18N_KEYS.ngplus),
		buggy: $i18n.t(TAG_I18N_KEYS.buggy)
	});

	type AchievementsUpdatedPayload = { game_id: string; achievements: Achievement[] };
	type ExportNotice = { message: string; type: 'success' | 'error' };
	type StatusFilter = 'all' | 'unlocked' | 'locked' | 'secrets';

	const ACH_BATCH_SIZE = 60;

	let achievements = $state<Achievement[]>([]);
	let activeView = $state<'achievements' | 'map'>('achievements');
	let MapComponent = $state<Component<GameProgressMapProps> | null>(null);
	let mapLoadPromise: Promise<void> | null = null;
	let visibleLimit = $state(ACH_BATCH_SIZE);
	let activeSetId = $state<string>('all');
	let filter = $state<StatusFilter>('all');
	let search = $state('');
	let sort = $state<'date' | 'rarity' | 'name'>('date');
	let sortOrder = $state<'asc' | 'desc'>('desc');
	let revealed = $state(false);
	let loading = $state(true);
	let loadedGameId = $state<string | null>(null);
	let loadRequestToken = 0;

	function ensureMapComponent() {
		if (MapComponent || mapLoadPromise) return;
		mapLoadPromise = import('$lib/game/GameProgressMap.svelte')
			.then((mod) => {
				MapComponent = mod.default;
			})
			.catch((e) => {
				console.error('Failed to load GameProgressMap:', e);
			})
			.finally(() => {
				mapLoadPromise = null;
			});
	}

	$effect(() => {
		if (activeView === 'map') {
			ensureMapComponent();
		}
	});

	function observeLoadMore(node: HTMLElement) {
		if (typeof IntersectionObserver === 'undefined') return;
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((entry) => entry.isIntersecting)) {
					visibleLimit += ACH_BATCH_SIZE;
				}
			},
			{ rootMargin: '500px 0px' }
		);
		observer.observe(node);
		return {
			destroy() {
				observer.disconnect();
			}
		};
	}

	function achievementsDiffer(prev: Achievement[], next: Achievement[]): boolean {
		if (prev === next) return false;
		if (prev.length !== next.length) return true;
		for (let i = 0; i < prev.length; i += 1) {
			const a = prev[i];
			const b = next[i];
			if (
				a.key !== b.key ||
				a.unlocked !== b.unlocked ||
				(a.unlocked_time ?? null) !== (b.unlocked_time ?? null) ||
				(a.progress ?? null) !== (b.progress ?? null) ||
				(a.max_progress ?? null) !== (b.max_progress ?? null) ||
				(a.name ?? '') !== (b.name ?? '') ||
				(a.desc ?? '') !== (b.desc ?? '') ||
				(a.icon ?? '') !== (b.icon ?? '') ||
				(a.icon_gray ?? '') !== (b.icon_gray ?? '') ||
				(a.rarity ?? '') !== (b.rarity ?? '') ||
				(a.completionpercentage ?? '') !== (b.completionpercentage ?? '') ||
				Boolean(a.hidden) !== Boolean(b.hidden) ||
				(a.groupid ?? 0) !== (b.groupid ?? 0) ||
				Boolean(a.archived) !== Boolean(b.archived) ||
				(a.note ?? null) !== (b.note ?? null)
			) {
				return true;
			}
			const aTags = a.tags ?? [];
			const bTags = b.tags ?? [];
			if (aTags.length !== bTags.length) return true;
			for (let j = 0; j < aTags.length; j += 1) {
				if (aTags[j] !== bTags[j]) return true;
			}
		}
		return false;
	}

	// Achievement row inline editing & popovers
	let editingAchKey = $state<string | null>(null);
	let savingAchEdit = $state(false);
	let editingMetaAchKey = $state<string | null>(null);
	let savingMetaNote = $state(false);
	let activeAchTagFilter = $state<'all' | AchievementTagKey>('all');
	let markersMenuOpen = $state(false);
	let exportMenuOpen = $state(false);
	let openRowMenuKey = $state<string | null>(null);

	// Collection tags inline editor
	let addingTag = $state(false);
	let newTag = $state('');
	let tagInputEl = $state<HTMLInputElement | null>(null);

	// Playtime & HLTB telemetry state (moved from GameSidebar)
	let editingPlaytime = $state(false);
	let editPlaytimeHours = $state(0);
	let editPlaytimeMins = $state(0);

	let hltbData = $derived(game ? ($hltbCache[game.id] ?? null) : null);
	let hltbLoading = $state(false);
	let editingHltb = $state(false);
	let customHltbMain = $state('');
	let customHltbExtra = $state('');
	let customHltb100 = $state('');

	let copiedKey = $state<string | null>(null);
	let copiedTimer: ReturnType<typeof setTimeout> | null = null;
	let pinnedKeys = $derived(game ? ($pinnedAchievementsCache[game.id] ?? []) : []);
	let exportNotice = $state<ExportNotice | null>(null);
	let exportNoticeTimer: ReturnType<typeof setTimeout> | null = null;
	let jumpedToken = $state<number | null>(null);
	let flashAchievementKey = $state('');
	let flashTimer: ReturnType<typeof setTimeout> | null = null;
	const rowRefs = new SvelteMap<string, HTMLElement>();

	$effect(() => {
		if (game?.id) selectedGameId.set(game.id);
	});

	const isTauriRuntime = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

	let lastInitializedGameId: string | null = null;
	$effect(() => {
		const gid = game?.id ?? null;
		if (gid === lastInitializedGameId) return;
		lastInitializedGameId = gid;
		visibleLimit = ACH_BATCH_SIZE;
		editingAchKey = null;
		editingMetaAchKey = null;
		activeAchTagFilter = 'all';
		markersMenuOpen = false;
		exportMenuOpen = false;
		openRowMenuKey = null;
		revealed = false;
		addingTag = false;
		newTag = '';
		editingPlaytime = false;
		editingHltb = false;

		if (!gid || !isTauriRuntime()) {
			hltbLoading = false;
			return;
		}

		initPinnedListener();
		void ensureGamePinned(gid);

		const gname = game?.name ?? '';
		if (!gname) {
			hltbLoading = false;
			return;
		}

		if (get(hltbCache)[gid]) {
			hltbLoading = false;
			return;
		}

		hltbLoading = true;
		void fetchHltbForGame(gid, gname, false).finally(() => {
			if (game?.id === gid) hltbLoading = false;
		});
	});

	$effect(() => {
		if (!game) {
			loadRequestToken += 1;
			loadedGameId = null;
			achievements = [];
			loading = false;
			return;
		}
		if (loadedGameId === game.id) return;
		loadedGameId = game.id;
		const initialList = game.achievements ?? [];
		if (initialList.length > 0) {
			achievements = initialList;
			loading = false;
		} else {
			achievements = [];
			loading = true;
		}
		const requestToken = ++loadRequestToken;
		void loadAchievements(game).then((result) => {
			if (requestToken !== loadRequestToken) return;
			if (achievementsDiffer(achievements, result)) {
				achievements = result;
			}
			loading = false;
		});
	});

	$effect(() => {
		void activeSetId;
		void filter;
		void search;
		void sort;
		void sortOrder;
		void activeAchTagFilter;
		visibleLimit = ACH_BATCH_SIZE;
	});

	let currentIndex = $derived($games.findIndex((g) => g.id === game?.id));
	let prevGame = $derived(currentIndex > 0 ? $games[currentIndex - 1] : null);
	let nextGame = $derived(
		currentIndex >= 0 && currentIndex < $games.length - 1 ? $games[currentIndex + 1] : null
	);
	let pinnedSet = $derived(new SvelteSet(pinnedKeys.map((k) => k.trim().toLowerCase())));
	let isRunning = $derived(Boolean(game && $runningGame?.game_id === game.id));
	let platformLabel = $derived(game ? getGamePlatformLabel(game) : '');
	let gamePlaytimeSeconds = $derived(game?.playtime_seconds ?? 0);

	let allTags = $derived.by(() => {
		if (!addingTag) return [];
		const tags = new SvelteSet<string>();
		$games.forEach((g) => g.tags?.forEach((t) => tags.add(t)));
		return Array.from(tags).sort();
	});

	let remainingHours = $derived(
		computeRemainingCompletionistHours(hltbData?.completionist_hours, gamePlaytimeSeconds)
	);

	function goToGame(id: string) {
		void goto(resolve('/(app)/games/[id]', { id }));
	}

	function isAchievementUnlocked(ach: Achievement): boolean {
		return ach.unlocked || Boolean(ach.unlocked_time);
	}

	function isAchievementMasked(ach: Achievement, isRevealed: boolean): boolean {
		return (ach.hidden ?? false) && !isAchievementUnlocked(ach) && !isRevealed;
	}

	function toggleRevealed() {
		revealed = !revealed;
		if (!revealed && editingMetaAchKey) {
			const edited = merged.find((a) => a.key === editingMetaAchKey);
			if (!edited || isAchievementMasked(edited, false)) editingMetaAchKey = null;
		}
	}

	async function toggleTagInput() {
		addingTag = !addingTag;
		if (addingTag) {
			await tick();
			tagInputEl?.focus();
		} else {
			newTag = '';
		}
	}

	function submitTag() {
		if (!game) return;
		const trimmed = newTag.trim();
		if (trimmed) {
			void addGameTag(game.id, trimmed);
			newTag = '';
			addingTag = false;
		}
	}

	function openPlaytimeEditor() {
		const secs = gamePlaytimeSeconds;
		editPlaytimeHours = Math.floor(secs / 3600);
		editPlaytimeMins = Math.floor((secs % 3600) / 60);
		editingHltb = false;
		editingPlaytime = true;
	}

	async function saveManualPlaytime() {
		if (!game) return;
		const gid = game.id;
		const totalSecs =
			Math.max(0, Math.floor(Number(editPlaytimeHours) || 0)) * 3600 +
			Math.max(0, Math.floor(Number(editPlaytimeMins) || 0)) * 60;
		try {
			await invoke('set_manual_playtime', { gameId: gid, playtimeSeconds: totalSecs });
			games.update((list) =>
				list.map((g) => (g.id === gid ? { ...g, playtime_seconds: totalSecs } : g))
			);
			editingPlaytime = false;
		} catch (e) {
			console.error('Failed to save playtime:', e);
		}
	}

	async function refreshHltb() {
		if (!game || hltbLoading) return;
		const gid = game.id;
		hltbLoading = true;
		try {
			await fetchHltbForGame(gid, game.name, true);
		} catch (e) {
			console.error('HLTB refresh error:', e);
		} finally {
			if (game?.id === gid) hltbLoading = false;
		}
	}

	function openHltbEditor() {
		customHltbMain = hltbData?.main_hours ? String(hltbData.main_hours) : '';
		customHltbExtra = hltbData?.main_extra_hours ? String(hltbData.main_extra_hours) : '';
		customHltb100 = hltbData?.completionist_hours ? String(hltbData.completionist_hours) : '';
		editingPlaytime = false;
		editingHltb = true;
	}

	async function saveCustomHltb() {
		if (!game) return;
		const gid = game.id;
		const parseOpt = (val: string): number | null => {
			const n = parseFloat(String(val).replace(',', '.'));
			return Number.isFinite(n) && n > 0 ? Math.round(n * 10) / 10 : null;
		};
		try {
			const updated = await invoke<HltbData>('set_custom_hltb_data', {
				gameId: gid,
				gameName: game.name,
				mainHours: parseOpt(customHltbMain),
				mainExtraHours: parseOpt(customHltbExtra),
				completionistHours: parseOpt(customHltb100)
			});
			setHltbEntry(gid, updated);
			if (game?.id === gid) {
				editingHltb = false;
			}
		} catch (e) {
			console.error('Failed to save custom HLTB:', e);
		}
	}

	onMount(() => {
		let destroyed = false;
		let unlisten: (() => void) | undefined;

		const handleKeydown = (e: KeyboardEvent) => {
			if (get(settingsOpen)) return;
			if (e.key === 'Escape' && (markersMenuOpen || exportMenuOpen || openRowMenuKey)) {
				markersMenuOpen = false;
				exportMenuOpen = false;
				openRowMenuKey = null;
				return;
			}
			if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
			if (
				e.target instanceof HTMLElement &&
				(e.target.tagName === 'INPUT' ||
					e.target.tagName === 'TEXTAREA' ||
					e.target.tagName === 'SELECT' ||
					e.target.isContentEditable)
			) {
				return;
			}
			if (e.key === 'ArrowLeft' && prevGame) goToGame(prevGame.id);
			else if (e.key === 'ArrowRight' && nextGame) goToGame(nextGame.id);
		};

		const handlePointerDown = (e: PointerEvent) => {
			const target = e.target instanceof Element ? e.target : null;
			if (markersMenuOpen && !target?.closest('[data-markers-popover]')) markersMenuOpen = false;
			if (exportMenuOpen && !target?.closest('[data-export-popover]')) exportMenuOpen = false;
			if (openRowMenuKey && !target?.closest('[data-row-menu-container]')) openRowMenuKey = null;
		};

		window.addEventListener('keydown', handleKeydown);
		window.addEventListener('pointerdown', handlePointerDown);

		if (isTauriRuntime()) {
			void listen<AchievementsUpdatedPayload>('achievements-updated', (event) => {
				const payload = event.payload;
				if (game && payload?.game_id === game.id && Array.isArray(payload.achievements)) {
					achievements = payload.achievements;
				}
			})
				.then((fn) => {
					if (destroyed) fn();
					else unlisten = fn;
				})
				.catch(() => {});
		}

		return () => {
			destroyed = true;
			unlisten?.();
			window.removeEventListener('keydown', handleKeydown);
			window.removeEventListener('pointerdown', handlePointerDown);
			if (flashTimer) clearTimeout(flashTimer);
			if (exportNoticeTimer) clearTimeout(exportNoticeTimer);
			if (copiedTimer) clearTimeout(copiedTimer);
		};
	});

	async function saveAchievementEdit(achKey: string, unlocked: boolean, dateTime: string) {
		if (!game || savingAchEdit) return;
		const gid = game.id;
		savingAchEdit = true;
		try {
			let unlockedTime: number | null = null;
			if (unlocked) {
				const parsedMs = dateTime ? new Date(dateTime).getTime() : Date.now();
				unlockedTime = Number.isFinite(parsedMs)
					? Math.floor(parsedMs / 1000)
					: Math.floor(Date.now() / 1000);
			}
			const updated = await invoke<Achievement[]>('set_achievement_state', {
				gameId: gid,
				achKey,
				unlocked,
				unlockedTime
			});
			if (updated && updated.length > 0) {
				if (game?.id === gid) achievements = updated;
				games.update((list) =>
					list.map((g) => {
						if (g.id !== gid) return g;
						const prevByKey = new SvelteMap<string, Achievement>(
							(g.achievements ?? []).map((prev) => [prev.key.trim().toLowerCase(), prev])
						);
						return {
							...g,
							achievements: updated.map((u) => {
								const prev = prevByKey.get(u.key.trim().toLowerCase());
								return prev
									? {
											...u,
											groupid: u.groupid ?? prev.groupid,
											archived: u.archived ?? prev.archived,
											note: u.note !== undefined ? u.note : prev.note,
											tags: u.tags !== undefined ? u.tags : prev.tags
										}
									: u;
							})
						};
					})
				);
			} else if (game?.id === gid) {
				const norm = achKey.trim().toLowerCase();
				achievements = achievements.map((a) =>
					a.key.trim().toLowerCase() === norm ? { ...a, unlocked, unlocked_time: unlockedTime } : a
				);
			}
			editingAchKey = null;
		} catch (e) {
			console.error('Failed to update achievement state:', e);
		} finally {
			savingAchEdit = false;
		}
	}

	function updateAchievementMetaLocal(
		gameId: string,
		achKey: string,
		patch: { note?: string | null; tags?: string[] }
	) {
		const norm = achKey.trim().toLowerCase();
		const patchItem = (item: Achievement): Achievement =>
			item.key.trim().toLowerCase() === norm ? { ...item, ...patch } : item;
		if (game?.id === gameId) achievements = achievements.map(patchItem);
		games.update((list) =>
			list.map((g) =>
				g.id === gameId ? { ...g, achievements: (g.achievements ?? []).map(patchItem) } : g
			)
		);
	}

	async function saveAchievementNote(achKey: string, rawNote: string) {
		if (!game || savingMetaNote) return;
		const gid = game.id;
		const trimmed = rawNote.trim();
		savingMetaNote = true;
		try {
			const saved = await invoke<string | null>('set_achievement_note', {
				gameId: gid,
				achKey,
				note: trimmed.length > 0 ? trimmed : null
			});
			updateAchievementMetaLocal(gid, achKey, { note: saved });
			if (editingMetaAchKey === achKey) editingMetaAchKey = null;
		} catch (e) {
			console.error('Failed to save achievement note:', e);
		} finally {
			savingMetaNote = false;
		}
	}

	async function clearAchievementNote(achKey: string) {
		if (!game || savingMetaNote) return;
		const gid = game.id;
		savingMetaNote = true;
		try {
			const saved = await invoke<string | null>('set_achievement_note', {
				gameId: gid,
				achKey,
				note: null
			});
			updateAchievementMetaLocal(gid, achKey, { note: saved });
		} catch (e) {
			console.error('Failed to clear achievement note:', e);
		} finally {
			savingMetaNote = false;
		}
	}

	async function toggleAchievementTag(ach: Achievement, tagKey: AchievementTagKey) {
		if (!game) return;
		const gid = game.id;
		const prevTags = normalizeAchievementTags(ach.tags);
		const nextTags = prevTags.includes(tagKey)
			? prevTags.filter((t) => t !== tagKey)
			: [...prevTags, tagKey];
		updateAchievementMetaLocal(gid, ach.key, { tags: nextTags });
		try {
			const saved = await invoke<string[]>('set_achievement_tags', {
				gameId: gid,
				achKey: ach.key,
				tags: nextTags
			});
			updateAchievementMetaLocal(gid, ach.key, { tags: saved });
		} catch (e) {
			console.error('Failed to update achievement tags:', e);
			updateAchievementMetaLocal(gid, ach.key, { tags: prevTags });
		}
	}

	async function togglePin(key: string) {
		if (!game) return;
		const gid = game.id;
		try {
			await togglePinnedCached(gid, key);
		} catch (e) {
			console.error('Failed to toggle pin:', e);
		}
	}

	function copyToClipboard(text: string, key: string) {
		void navigator.clipboard.writeText(text);
		copiedKey = key;
		if (copiedTimer) clearTimeout(copiedTimer);
		copiedTimer = setTimeout(() => {
			if (copiedKey === key) copiedKey = null;
			copiedTimer = null;
		}, 2000);
	}

	function showExportNotice(message: string, type: 'success' | 'error' = 'success') {
		exportNotice = { message, type };
		if (exportNoticeTimer) clearTimeout(exportNoticeTimer);
		exportNoticeTimer = setTimeout(() => {
			exportNotice = null;
			exportNoticeTimer = null;
		}, 4000);
	}

	async function handleExportGame() {
		if (!game) return;
		exportMenuOpen = false;
		try {
			showExportNotice(await exportGame(game), 'success');
		} catch {
			showExportNotice(get(i18n).t('game.exportFailed'), 'error');
		}
	}

	async function handleExportGamePdf() {
		if (!game) return;
		exportMenuOpen = false;
		try {
			const t = get(i18n).t;
			const unlocked = progress.unlockedAll;
			const total = progress.totalAll;
			let content = `${t('game.pdf.game')}: ${game.name}\n${t('game.pdf.id')}: ${game.id}\n`;
			content += `${t('game.pdf.source')}: ${typeof game.source === 'object' ? game.source.type : game.source}\n`;
			content += `${t('game.progressLabel')}: ${unlocked}/${total} (${total > 0 ? globalPctDisplay : 0}%)\n\n`;
			content += `${t('game.pdf.unlockedAchievements')}\n--------------------------\n`;
			publicAchievements
				.filter((a) => isAchievementUnlocked(a))
				.forEach((a) => {
					content += `[X] ${a.name}\n`;
				});
			showExportNotice(await exportSummaryPdf(game.name, content), 'success');
		} catch (err) {
			console.error('PDF Export Error:', err);
			showExportNotice(String(err), 'error');
		}
	}

	let merged = $derived.by((): Achievement[] => {
		if (!game) return [];
		const gameAchievements = game.achievements ?? [];
		if (achievements === gameAchievements) return gameAchievements;
		if (gameAchievements.length === 0) return achievements;
		const stateMap = new SvelteMap<string, Achievement>(
			achievements.map((a) => [a.key.trim().toLowerCase(), a])
		);
		const seenKeys = new SvelteSet<string>();
		const list: Achievement[] = (game.achievements ?? []).map((s: Achievement) => {
			const normKey = s.key.trim().toLowerCase();
			seenKeys.add(normKey);
			const live = stateMap.get(normKey);
			return {
				...s,
				name: live?.name || s.name || s.key,
				unlocked: live?.unlocked ?? s.unlocked ?? false,
				unlocked_time:
					live?.unlocked_time !== undefined ? live.unlocked_time : (s.unlocked_time ?? null),
				rarity: live?.rarity || s.rarity || '',
				completionpercentage: live?.completionpercentage || s.completionpercentage || '',
				desc: live?.desc || s.desc || '',
				icon: live?.icon || s.icon || '',
				icon_gray: live?.icon_gray || s.icon_gray || '',
				progress: live?.progress ?? s.progress ?? null,
				max_progress: live?.max_progress ?? s.max_progress ?? null,
				groupid: s.groupid || live?.groupid || 0,
				archived: Boolean(s.archived || live?.archived),
				note: live ? (live.note !== undefined ? live.note : (s.note ?? null)) : (s.note ?? null),
				tags: live ? (live.tags !== undefined ? live.tags : (s.tags ?? [])) : (s.tags ?? [])
			};
		});
		for (const live of achievements) {
			const normKey = live.key.trim().toLowerCase();
			if (!seenKeys.has(normKey)) {
				seenKeys.add(normKey);
				list.push({
					...live,
					groupid: live.groupid ?? 0,
					archived: live.archived ?? false,
					note: live.note ?? null,
					tags: live.tags ?? []
				});
			}
		}
		return list;
	});

	let progress = $derived(
		computeGameProgress(merged, game?.achievement_groups, $i18n.t('game.baseGame'))
	);
	let isPlatinum = $derived(progress.isPlatinum);
	let hasSets = $derived(progress.sections.length > 1 || progress.hasDlc);
	let publicAchievements = $derived(progress.sections.flatMap((s) => s.achievements));
	let secretCount = $derived(publicAchievements.filter((a) => Boolean(a.hidden)).length);

	let achTagStats = $derived.by(() => {
		let missableRemaining = 0;
		const total: Record<AchievementTagKey, number> = {
			missable: 0,
			multi: 0,
			ngplus: 0,
			buggy: 0
		};
		for (const ach of publicAchievements) {
			if (isAchievementMasked(ach, revealed)) continue;
			const tags = normalizeAchievementTags(ach.tags);
			if (tags.length === 0) continue;
			const unlocked = isAchievementUnlocked(ach);
			for (const tag of tags) {
				total[tag] += 1;
				if (tag === 'missable' && !unlocked) missableRemaining += 1;
			}
		}
		return { missableRemaining, total };
	});

	let prevSetGameId: string | null = null;
	$effect(() => {
		const gid = game?.id ?? null;
		if (gid !== prevSetGameId) {
			prevSetGameId = gid;
			activeSetId = 'all';
			return;
		}
		if (activeSetId !== 'all' && !progress.sections.some((s) => s.id === activeSetId)) {
			activeSetId = 'all';
		}
	});

	const formatPct = (unlocked: number, total: number, raw: number) =>
		total <= 0 ? 0 : unlocked === total ? 100 : Math.min(99, Math.max(0, Math.round(raw)));

	let platinumPctDisplay = $derived(
		formatPct(progress.unlockedBase, progress.totalBase, progress.platinumPct)
	);
	let globalPctDisplay = $derived(
		formatPct(progress.unlockedAll, progress.totalAll, progress.globalPct)
	);
	let globalAchievementHighlight = $derived($searchQuery.trim().toLowerCase());

	function filterAndSortAchievements(list: Achievement[]): Achievement[] {
		const secretTitle = $i18n.t('game.secretAchievement');
		let result = list;
		if (filter === 'unlocked') result = result.filter((a) => isAchievementUnlocked(a));
		else if (filter === 'locked') result = result.filter((a) => !isAchievementUnlocked(a));
		else if (filter === 'secrets') result = result.filter((a) => Boolean(a.hidden));

		const tagFilter = activeAchTagFilter;
		if (tagFilter !== 'all') {
			result = result.filter(
				(a) =>
					!isAchievementMasked(a, revealed) && normalizeAchievementTags(a.tags).includes(tagFilter)
			);
		}

		const localQuery = search.trim().toLowerCase();
		if (localQuery) {
			const secretLower = secretTitle.toLowerCase();
			result = result.filter((a) =>
				isAchievementMasked(a, revealed)
					? secretLower.includes(localQuery)
					: a.name.toLowerCase().includes(localQuery) ||
						(a.desc ?? '').toLowerCase().includes(localQuery) ||
						(a.note ?? '').toLowerCase().includes(localQuery)
			);
		}

		const sorted = [...result];
		const mult = sortOrder === 'asc' ? 1 : -1;
		if (sort === 'date') {
			sorted.sort((a, b) => {
				const aU = isAchievementUnlocked(a);
				const bU = isAchievementUnlocked(b);
				if (aU && bU) return ((a.unlocked_time ?? 0) - (b.unlocked_time ?? 0)) * mult;
				return aU ? -1 : bU ? 1 : 0;
			});
		} else if (sort === 'rarity') {
			sorted.sort(
				(a, b) =>
					((parseFloat(a.completionpercentage) || 100) -
						(parseFloat(b.completionpercentage) || 100)) *
					mult
			);
		} else {
			sorted.sort((a, b) => {
				const nA = isAchievementMasked(a, revealed) ? secretTitle : a.name;
				const nB = isAchievementMasked(b, revealed) ? secretTitle : b.name;
				return nA.localeCompare(nB) * mult;
			});
		}
		return sorted;
	}

	let activeSections = $derived(
		activeSetId === 'all'
			? progress.sections
			: progress.sections.filter((s) => s.id === activeSetId)
	);
	let activeSetAchievements = $derived(activeSections.flatMap((s) => s.achievements));
	let filterCounts = $derived.by(() => {
		let unlocked = 0;
		let locked = 0;
		let secrets = 0;
		for (const ach of activeSetAchievements) {
			if (isAchievementUnlocked(ach)) unlocked += 1;
			else locked += 1;
			if (ach.hidden) secrets += 1;
		}
		return { all: activeSetAchievements.length, unlocked, locked, secrets };
	});

	let statusFilterItems = $derived<FilterPillItem[]>([
		{ id: 'all', label: $i18n.t('library.filter.all'), count: filterCounts.all },
		{ id: 'unlocked', label: $i18n.t('game.unlocked'), count: filterCounts.unlocked },
		{ id: 'locked', label: $i18n.t('game.locked'), count: filterCounts.locked },
		{ id: 'secrets', label: $i18n.t('game.filterSecrets'), count: filterCounts.secrets }
	]);

	let setFilterItems = $derived<FilterPillItem[]>([
		{
			id: 'all',
			label: $i18n.t('game.allSets'),
			suffix: `${progress.unlockedAll}/${progress.totalAll}`
		},
		...progress.sections.map((section) => ({
			id: section.id,
			label: section.isDlc ? `${$i18n.t('game.dlcBadge')} · ${section.title}` : section.title,
			suffix: `${section.unlocked}/${section.total}`
		}))
	]);

	let visibleSections = $derived(
		activeSections.map((section) => ({
			...section,
			displayPct: formatPct(section.unlocked, section.total, section.pct),
			filteredAchievements: filterAndSortAchievements(section.achievements)
		}))
	);
	let flatFiltered = $derived(
		visibleSections.flatMap((section) =>
			section.filteredAchievements.map((ach) => ({
				ach,
				isArchived: Boolean(ach.archived || section.archived)
			}))
		)
	);
	let filteredCount = $derived(flatFiltered.length);
	let hasMoreAchievements = $derived(filteredCount > visibleLimit);
	let flatVisible = $derived(
		filteredCount > visibleLimit ? flatFiltered.slice(0, visibleLimit) : flatFiltered
	);
	let visibleSectionsCapped = $derived.by(() => {
		let remaining = visibleLimit;
		return visibleSections.map((section) => {
			if (remaining <= 0) {
				return { ...section, renderedAchievements: [] as Achievement[] };
			}
			const list = section.filteredAchievements;
			if (list.length <= remaining) {
				remaining -= list.length;
				return { ...section, renderedAchievements: list };
			}
			const sliced = list.slice(0, remaining);
			remaining = 0;
			return { ...section, renderedAchievements: sliced };
		});
	});
	let visibleTotalCount = $derived(
		activeSections.reduce((acc, s) => acc + s.achievements.length, 0)
	);
	let unlockedCount = $derived(progress.hasDlc ? progress.unlockedAll : progress.unlockedBase);
	let totalCount = $derived(progress.hasDlc ? progress.totalAll : progress.totalBase);
	let hasActiveFilter = $derived(
		filter !== 'all' ||
			search.trim().length > 0 ||
			activeAchTagFilter !== 'all' ||
			activeSetId !== 'all'
	);

	let mapAchievements = $derived.by(() => {
		if (activeView !== 'map') return [];
		const secretLabel = $i18n.t('game.secretAchievement');
		const unlocked = publicAchievements
			.filter((a) => isAchievementUnlocked(a))
			.sort((a, b) => (a.unlocked_time ?? 0) - (b.unlocked_time ?? 0));
		const locked = publicAchievements
			.filter((a) => !isAchievementUnlocked(a))
			.sort((a, b) => {
				const rA = parseFloat(a.completionpercentage);
				const rB = parseFloat(b.completionpercentage);
				const nA = Number.isFinite(rA) ? rA : Number.POSITIVE_INFINITY;
				const nB = Number.isFinite(rB) ? rB : Number.POSITIVE_INFINITY;
				const tA = isAchievementMasked(a, revealed) ? secretLabel : a.name;
				const tB = isAchievementMasked(b, revealed) ? secretLabel : b.name;
				return nB - nA || tA.localeCompare(tB);
			});
		return [...unlocked, ...locked];
	});

	const normKey = (key: string) => (key || '').trim().toLowerCase();

	function trackAchievementRow(node: HTMLElement, key: string) {
		const normalized = normKey(key);
		rowRefs.set(normalized, node);
		return {
			destroy() {
				rowRefs.delete(normalized);
			}
		};
	}

	function triggerAchievementFlash(key: string) {
		flashAchievementKey = key;
		if (flashTimer) clearTimeout(flashTimer);
		flashTimer = setTimeout(() => {
			flashAchievementKey = '';
			flashTimer = null;
		}, 1800);
	}

	const delay = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

	async function scrollToAchievementKey(rawKey: string) {
		clearAllFilters();
		visibleLimit = Number.POSITIVE_INFINITY;
		activeView = 'achievements';
		const normalized = normKey(rawKey);
		let target: HTMLElement | undefined;
		for (let i = 0; i < 20; i += 1) {
			await tick();
			target = rowRefs.get(normalized);
			if (target) break;
			await delay(50);
		}
		if (target) {
			target.scrollIntoView({ behavior: 'smooth', block: 'center' });
			triggerAchievementFlash(normalized);
		}
	}

	$effect(() => {
		const intent = $achievementJumpIntent;
		if (!intent || !game || intent.gameId !== game.id || jumpedToken === intent.token) return;
		jumpedToken = intent.token;
		void scrollToAchievementKey(intent.achievementKey).finally(() =>
			achievementJumpIntent.set(null)
		);
	});

	function clearAllFilters() {
		activeSetId = 'all';
		filter = 'all';
		activeAchTagFilter = 'all';
		search = '';
	}

	function toggleQuickMarker(tagKey: AchievementTagKey) {
		activeView = 'achievements';
		const next = activeAchTagFilter === tagKey ? 'all' : tagKey;
		activeAchTagFilter = next;
		if (next !== 'all') activeSetId = 'all';
	}

	function toggleQuickSecrets() {
		activeView = 'achievements';
		const next = filter === 'secrets' ? 'all' : 'secrets';
		filter = next;
		if (next === 'secrets') activeSetId = 'all';
	}
</script>

{#snippet achCard(ach: Achievement, isArchived: boolean)}
	<AchievementRow
		{ach}
		variant="card"
		{isArchived}
		{revealed}
		pinned={pinnedSet.has(normKey(ach.key))}
		copied={copiedKey === ach.key}
		menuOpen={openRowMenuKey === ach.key}
		editingAch={editingAchKey === ach.key}
		editingMeta={editingMetaAchKey === ach.key}
		{savingAchEdit}
		{savingMetaNote}
		globalHighlight={globalAchievementHighlight}
		isFlashing={flashAchievementKey === normKey(ach.key)}
		{tagLabels}
		trackRow={trackAchievementRow}
		onTogglePin={(k) => void togglePin(k)}
		onToggleMenu={(k) => (openRowMenuKey = openRowMenuKey === k ? null : k)}
		onCloseMenu={() => (openRowMenuKey = null)}
		onOpenAchEditor={(a) => {
			editingMetaAchKey = null;
			editingAchKey = editingAchKey === a.key ? null : a.key;
		}}
		onCloseAchEditor={() => (editingAchKey = null)}
		onSaveAchEdit={(k, unlocked, dt) => void saveAchievementEdit(k, unlocked, dt)}
		onOpenMetaEditor={(a) => {
			editingAchKey = null;
			editingMetaAchKey = editingMetaAchKey === a.key ? null : a.key;
		}}
		onCloseMetaEditor={() => (editingMetaAchKey = null)}
		onSaveNote={(k, note) => void saveAchievementNote(k, note)}
		onClearNote={(k) => void clearAchievementNote(k)}
		onToggleTag={(a, t) => void toggleAchievementTag(a, t)}
		onCopyName={copyToClipboard}
		onFindGuide={(name) =>
			game &&
			void open(
				`https://www.google.com/search?q=${encodeURIComponent(`${game.name} ${name} achievement guide`)}`
			).catch(() => {})}
	/>
{/snippet}

{#if !game}
	<div class="not-found">{$i18n.t('game.notFound')}</div>
{:else}
	<div class="game-page">
		<HeroBanner {game} {isRunning}>
			{#snippet actions()}
				<div class="hero-pills-row">
					{#if platformLabel}
						<span class="meta-pill is-platform">{platformLabel}</span>
					{/if}
					{#each game.genres ?? [] as genre (genre)}
						<span class="meta-pill">{genre}</span>
					{/each}
					{#each game.tags ?? [] as tag (tag)}
						<span class="meta-pill is-collection">
							<span>{tag}</span>
							<button
								type="button"
								class="meta-pill-remove"
								onclick={() => void removeGameTag(game.id, tag)}
								title={$i18n.t('game.removeTag')}
								aria-label={`${$i18n.t('game.removeTag')} ${tag}`}
							>
								×
							</button>
						</span>
					{/each}

					{#if addingTag}
						<div class="tag-inline-form">
							<input
								bind:this={tagInputEl}
								type="text"
								class="tag-inline-input"
								placeholder={$i18n.t('game.addTag')}
								aria-label={$i18n.t('game.addTag')}
								bind:value={newTag}
								list="existing-tags"
								onkeydown={(e) => {
									if (e.key === 'Enter') {
										e.preventDefault();
										submitTag();
									} else if (e.key === 'Escape') {
										newTag = '';
										addingTag = false;
									}
								}}
							/>
							<datalist id="existing-tags">
								{#each allTags as tag (tag)}
									<option value={tag}></option>
								{/each}
							</datalist>
							<button
								type="button"
								class="tag-inline-btn is-confirm"
								aria-label={$i18n.t('game.showTagInput')}
								onclick={submitTag}
							>
								+
							</button>
							<button
								type="button"
								class="tag-inline-btn"
								aria-label={$i18n.t('game.cancel')}
								onclick={() => {
									newTag = '';
									addingTag = false;
								}}
							>
								×
							</button>
						</div>
					{:else}
						<button
							type="button"
							class="meta-pill-add"
							aria-expanded={addingTag}
							aria-label={$i18n.t('game.showTagInput')}
							title={$i18n.t('game.showTagInput')}
							onclick={() => void toggleTagInput()}
						>
							+
						</button>
					{/if}
				</div>
			{/snippet}
		</HeroBanner>

		<div class="page-body">
			<!-- Bento Strip: 2 equal columns -->
			<div class="bento-strip">
				<BentoCard title={$i18n.t('game.progressCardTitle')}>
					{#snippet headerRight()}
						{#if isPlatinum}
							<span class="platinum-badge tabular-nums">
								<svg
									width="12"
									height="12"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2.2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
									<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
									<path d="M4 22h16" />
									<path d="M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22" />
									<path d="M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22" />
									<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
								</svg>
								<span>{$i18n.t('game.completedLabel')}</span>
							</span>
						{/if}
					{/snippet}

					<div class="progress-card-content">
						<div class="progress-headline tabular-nums" class:is-gold={isPlatinum}>
							<span class="progress-ratio">
								{progress.unlockedBase} / {progress.totalBase}
							</span>
							<span class="progress-sep">•</span>
							<span class="progress-pct">{platinumPctDisplay}%</span>
						</div>

						{#if progress.hasDlc}
							<div class="progress-bars-stack">
								<div class="progress-bar-group">
									<div class="progress-bar-meta">
										<span class="progress-bar-label">{$i18n.t('game.platinumProgress')}</span>
										<span class="progress-bar-val tabular-nums" class:is-gold={isPlatinum}>
											{progress.unlockedBase} / {progress.totalBase} • {platinumPctDisplay}%
										</span>
									</div>
									<div class="progress-track">
										<div
											class="progress-fill"
											class:is-gold={isPlatinum}
											style:width="{progress.platinumPct}%"
										></div>
									</div>
								</div>

								<div class="progress-bar-group">
									<div class="progress-bar-meta">
										<span class="progress-bar-label">{$i18n.t('game.totalProgressWithDlc')}</span>
										<span
											class="progress-bar-val tabular-nums"
											class:is-gold={globalPctDisplay === 100}
										>
											{progress.unlockedAll} / {progress.totalAll} • {globalPctDisplay}%
										</span>
									</div>
									<div class="progress-track">
										<div
											class="progress-fill"
											class:is-gold={globalPctDisplay === 100}
											style:width="{progress.globalPct}%"
										></div>
									</div>
								</div>
							</div>
						{:else}
							<div class="progress-track">
								<div
									class="progress-fill"
									class:is-gold={isPlatinum}
									style:width="{progress.platinumPct}%"
								></div>
							</div>
						{/if}

						<div class="progress-counters-row">
							<button
								type="button"
								class="counter-chip tabular-nums"
								class:active={filter === 'secrets'}
								class:is-muted={secretCount === 0}
								aria-pressed={filter === 'secrets'}
								onclick={toggleQuickSecrets}
							>
								<svg
									width="11"
									height="11"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2.1"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
									<path d="M7 11V7a5 5 0 0 1 10 0v4" />
								</svg>
								<span>{$i18n.t('game.secretsCount', { count: secretCount })}</span>
							</button>

							{#each ACHIEVEMENT_TAG_KEYS as tagKey (tagKey)}
								{@const count = achTagStats.total[tagKey]}
								{@const active = activeAchTagFilter === tagKey}
								{@const missableTitle =
									tagKey === 'missable' && achTagStats.missableRemaining > 0
										? achTagStats.missableRemaining === 1
											? $i18n.t('game.tag.missableRemainingOne', { count: 1 })
											: $i18n.t('game.tag.missableRemainingMany', {
													count: achTagStats.missableRemaining
												})
										: tagLabels[tagKey]}
								<button
									type="button"
									class="counter-chip tabular-nums"
									class:active
									class:is-muted={count === 0}
									aria-pressed={active}
									title={missableTitle}
									onclick={() => toggleQuickMarker(tagKey)}
								>
									<span>{tagLabels[tagKey]}</span>
									<span class="counter-chip-num">{count}</span>
								</button>
							{/each}
						</div>
					</div>
				</BentoCard>

				<BentoCard title={$i18n.t('game.timeAndHltb')}>
					{#snippet headerRight()}
						<button
							type="button"
							class="card-icon-btn"
							class:active={editingHltb}
							aria-label={$i18n.t('game.hltb.editManual')}
							title={$i18n.t('game.hltb.editManual')}
							aria-expanded={editingHltb}
							onclick={() => (editingHltb ? (editingHltb = false) : openHltbEditor())}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<path d="M12 20h9" />
								<path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" />
							</svg>
						</button>
						<button
							type="button"
							class="card-icon-btn"
							class:is-spinning={hltbLoading}
							disabled={hltbLoading}
							aria-label={$i18n.t('game.hltb.refresh')}
							title={$i18n.t('game.hltb.refresh')}
							onclick={() => void refreshHltb()}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<polyline points="23 4 23 10 17 10" />
								<path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10" />
							</svg>
						</button>
					{/snippet}

					<div class="time-card-content">
						<div class="time-primary-grid">
							<div class="metric-cell">
								<span class="metric-label">{$i18n.t('game.playtime')}</span>
								<div class="metric-value-row">
									<span class="metric-value-lg tabular-nums">
										{formatPlaytime(gamePlaytimeSeconds)}
									</span>
									<button
										type="button"
										class="card-icon-btn is-sm"
										class:active={editingPlaytime}
										aria-label={$i18n.t('game.editPlaytime')}
										title={$i18n.t('game.editPlaytime')}
										aria-expanded={editingPlaytime}
										onclick={() =>
											editingPlaytime ? (editingPlaytime = false) : openPlaytimeEditor()}
									>
										<svg
											width="12"
											height="12"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
											aria-hidden="true"
										>
											<path d="M12 20h9" />
											<path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z" />
										</svg>
									</button>
								</div>
							</div>

							<div class="metric-cell">
								<span class="metric-label">{$i18n.t('game.hltbRemaining')}</span>
								<span class="metric-value-lg tabular-nums" class:is-gold={isPlatinum}>
									{isPlatinum
										? $i18n.t('game.completedLabel')
										: remainingHours !== null
											? `~${formatRemainingTimeHours(remainingHours)}`
											: '—'}
								</span>
							</div>
						</div>

						{#if editingPlaytime}
							<div class="telemetry-editor">
								<div class="telemetry-pt-inputs">
									<input
										type="number"
										min="0"
										bind:value={editPlaytimeHours}
										class="telemetry-input tabular-nums"
										aria-label={$i18n.t('game.hours')}
										title={$i18n.t('game.hours')}
										onkeydown={(e) => {
											if (e.key === 'Enter') void saveManualPlaytime();
											else if (e.key === 'Escape') editingPlaytime = false;
										}}
									/>
									<span class="telemetry-unit">h</span>
									<input
										type="number"
										min="0"
										max="59"
										bind:value={editPlaytimeMins}
										class="telemetry-input tabular-nums"
										aria-label={$i18n.t('game.minutes')}
										title={$i18n.t('game.minutes')}
										onkeydown={(e) => {
											if (e.key === 'Enter') void saveManualPlaytime();
											else if (e.key === 'Escape') editingPlaytime = false;
										}}
									/>
									<span class="telemetry-unit">m</span>
								</div>
								<div class="telemetry-actions">
									<button
										type="button"
										class="telemetry-btn is-primary"
										onclick={() => void saveManualPlaytime()}
									>
										{$i18n.t('game.save')}
									</button>
									<button
										type="button"
										class="telemetry-btn"
										onclick={() => (editingPlaytime = false)}
									>
										{$i18n.t('game.cancel')}
									</button>
								</div>
							</div>
						{/if}

						{#if editingHltb}
							<div class="telemetry-editor is-column">
								<div class="telemetry-hltb-fields">
									<label class="telemetry-field">
										<span>{$i18n.t('game.hltb.mainShort')}</span>
										<input
											type="number"
											step="0.5"
											min="0"
											bind:value={customHltbMain}
											placeholder="15"
											class="telemetry-input tabular-nums"
											onkeydown={(e) => {
												if (e.key === 'Enter') void saveCustomHltb();
												else if (e.key === 'Escape') editingHltb = false;
											}}
										/>
									</label>
									<label class="telemetry-field">
										<span>{$i18n.t('game.hltb.extraShort')}</span>
										<input
											type="number"
											step="0.5"
											min="0"
											bind:value={customHltbExtra}
											placeholder="28"
											class="telemetry-input tabular-nums"
											onkeydown={(e) => {
												if (e.key === 'Enter') void saveCustomHltb();
												else if (e.key === 'Escape') editingHltb = false;
											}}
										/>
									</label>
									<label class="telemetry-field">
										<span>{$i18n.t('game.hltb.compShort')}</span>
										<input
											type="number"
											step="0.5"
											min="0"
											bind:value={customHltb100}
											placeholder="45"
											class="telemetry-input tabular-nums"
											onkeydown={(e) => {
												if (e.key === 'Enter') void saveCustomHltb();
												else if (e.key === 'Escape') editingHltb = false;
											}}
										/>
									</label>
								</div>
								<div class="telemetry-actions">
									<button
										type="button"
										class="telemetry-btn is-primary"
										onclick={() => void saveCustomHltb()}
									>
										{$i18n.t('game.save')}
									</button>
									<button type="button" class="telemetry-btn" onclick={() => (editingHltb = false)}>
										{$i18n.t('game.cancel')}
									</button>
								</div>
							</div>
						{/if}

						<div class="hltb-row">
							<div class="metric-cell">
								<span class="metric-label" title={$i18n.t('game.hltb.main')}>
									{$i18n.t('game.hltb.main')}
								</span>
								<span class="metric-value-sm tabular-nums">
									{hltbLoading ? '…' : hltbData?.main_hours ? `${hltbData.main_hours}h` : '—'}
								</span>
							</div>
							<div class="metric-cell">
								<span class="metric-label" title={$i18n.t('game.hltb.extra')}>
									{$i18n.t('game.hltb.extra')}
								</span>
								<span class="metric-value-sm tabular-nums">
									{hltbLoading
										? '…'
										: hltbData?.main_extra_hours
											? `${hltbData.main_extra_hours}h`
											: '—'}
								</span>
							</div>
							<div class="metric-cell">
								<span class="metric-label" title={$i18n.t('game.hltb.completionist')}>
									{$i18n.t('game.hltb.completionist')}
								</span>
								<span class="metric-value-sm tabular-nums">
									{hltbLoading
										? '…'
										: hltbData?.completionist_hours
											? `${hltbData.completionist_hours}h`
											: '—'}
								</span>
							</div>
						</div>
					</div>
				</BentoCard>
			</div>

			<!-- Sticky Action Bar -->
			<div class="game-action-bar">
				<div class="action-bar-left">
					<button
						type="button"
						class="action-pill is-favorite"
						class:active={game.is_favorite}
						aria-pressed={game.is_favorite}
						aria-label={$i18n.t(
							game.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
						)}
						title={$i18n.t(
							game.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
						)}
						onclick={() => void toggleGameFavorite(game.id)}
					>
						<svg
							width="14"
							height="14"
							viewBox="0 0 24 24"
							fill={game.is_favorite ? 'currentColor' : 'none'}
							stroke="currentColor"
							stroke-width="2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path
								d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"
							/>
						</svg>
						<span>{$i18n.t('game.favorite')}</span>
					</button>

					<button
						type="button"
						class="action-pill"
						class:active={activeView === 'map'}
						aria-pressed={activeView === 'map'}
						onclick={() => (activeView = activeView === 'map' ? 'achievements' : 'map')}
					>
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
							<polygon points="1 6 1 22 8 18 16 22 23 18 23 2 16 6 8 2 1 6" />
							<line x1="8" y1="2" x2="8" y2="18" />
							<line x1="16" y1="6" x2="16" y2="22" />
						</svg>
						<span>{$i18n.t('game.progressMapBtn')}</span>
					</button>

					<div class="action-dropdown-wrap" data-export-popover>
						<button
							type="button"
							class="action-pill"
							class:active={exportMenuOpen}
							aria-haspopup="menu"
							aria-expanded={exportMenuOpen}
							onclick={() => (exportMenuOpen = !exportMenuOpen)}
						>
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
							<span>{$i18n.t('game.export')}</span>
							<svg
								class="chevron-icon"
								class:is-open={exportMenuOpen}
								width="11"
								height="11"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2.4"
								aria-hidden="true"
							>
								<polyline points="6 9 12 15 18 9" />
							</svg>
						</button>

						{#if exportMenuOpen}
							<div class="popover-menu is-left" role="menu">
								<button
									type="button"
									role="menuitem"
									class="popover-menu-item"
									onclick={() => void handleExportGame()}
								>
									<span>{$i18n.t('game.exportJson')}</span>
								</button>
								<button
									type="button"
									role="menuitem"
									class="popover-menu-item"
									onclick={() => void handleExportGamePdf()}
								>
									<span>{$i18n.t('game.exportPdf')}</span>
								</button>
								<div class="popover-menu-sep" role="separator"></div>
								<button
									type="button"
									role="menuitem"
									class="popover-menu-item"
									onclick={() => {
										exportMenuOpen = false;
										void openProfilesFolder();
									}}
								>
									<span>{$i18n.t('game.exportFolder')}</span>
								</button>
							</div>
						{/if}
					</div>
				</div>

				<div class="action-bar-right">
					<nav class="action-nav-pill" aria-label="Game navigation">
						<button
							type="button"
							class="action-nav-step"
							disabled={!prevGame}
							aria-label={$i18n.t('game.prevGame')}
							title={prevGame ? prevGame.name || prevGame.id : $i18n.t('game.prevGame')}
							onclick={() => prevGame && goToGame(prevGame.id)}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2.2"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<path d="M15 18l-6-6 6-6" />
							</svg>
						</button>
						<span class="action-nav-count tabular-nums">
							{currentIndex >= 0 ? currentIndex + 1 : 0} / {$games.length}
						</span>
						<button
							type="button"
							class="action-nav-step"
							disabled={!nextGame}
							aria-label={$i18n.t('game.nextGame')}
							title={nextGame ? nextGame.name || nextGame.id : $i18n.t('game.nextGame')}
							onclick={() => nextGame && goToGame(nextGame.id)}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2.2"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<path d="M9 18l6-6-6-6" />
							</svg>
						</button>
					</nav>
				</div>
			</div>

			<!-- Main Section: Achievements or Progress Map -->
			<section class="achievements-section">
				<div class="view-panel">
					{#if activeView === 'map'}
						<div class="map-toolbar">
							<button type="button" class="eye-pill" onclick={() => (activeView = 'achievements')}>
								<svg
									width="13"
									height="13"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="2.2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<path d="M19 12H5" />
									<polyline points="12 19 5 12 12 5" />
								</svg>
								<span>{$i18n.t('game.backToAchievements')}</span>
							</button>

							<button
								type="button"
								class="eye-pill"
								class:active={revealed}
								aria-pressed={revealed}
								onclick={toggleRevealed}
							>
								{#if revealed}
									<svg
										width="13"
										height="13"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2"
										stroke-linecap="round"
										stroke-linejoin="round"
										aria-hidden="true"
									>
										<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
										<circle cx="12" cy="12" r="3" />
									</svg>
								{:else}
									<svg
										width="13"
										height="13"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2"
										stroke-linecap="round"
										stroke-linejoin="round"
										aria-hidden="true"
									>
										<path
											d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"
										/>
										<line x1="1" y1="1" x2="23" y2="23" />
									</svg>
								{/if}
								<span>{$i18n.t(revealed ? 'game.hideSecrets' : 'game.revealSecrets')}</span>
							</button>
						</div>

						{#if MapComponent}
							<MapComponent
								{mapAchievements}
								{unlockedCount}
								{totalCount}
								{revealed}
								onSelectAchievement={(key) => void scrollToAchievementKey(key)}
							/>
						{:else}
							<div class="state-msg">{$i18n.t('game.loading')}</div>
						{/if}
					{:else}
						{#if hasSets}
							<div class="sets-strip">
								<FilterPills
									items={setFilterItems}
									activeId={activeSetId}
									onchange={(id) => (activeSetId = id)}
									size="sm"
									ariaLabel={$i18n.t('game.allSets')}
								/>
							</div>
						{/if}

						<header class="ach-controls-bar">
							<div class="ach-controls-left">
								<FilterPills
									items={statusFilterItems}
									activeId={filter}
									onchange={(id) => (filter = id as StatusFilter)}
									ariaLabel={$i18n.t('games.filter.status')}
								/>

								<button
									type="button"
									class="eye-pill"
									class:active={revealed}
									aria-pressed={revealed}
									onclick={toggleRevealed}
								>
									{#if revealed}
										<svg
											width="13"
											height="13"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
											aria-hidden="true"
										>
											<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
											<circle cx="12" cy="12" r="3" />
										</svg>
									{:else}
										<svg
											width="13"
											height="13"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
											aria-hidden="true"
										>
											<path
												d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"
											/>
											<line x1="1" y1="1" x2="23" y2="23" />
										</svg>
									{/if}
									<span>{$i18n.t(revealed ? 'game.hideSecrets' : 'game.revealSecrets')}</span>
								</button>
							</div>

							<div class="ach-controls-right">
								<div class="search-wrap">
									<svg
										width="13"
										height="13"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2.2"
										aria-hidden="true"
									>
										<circle cx="11" cy="11" r="8" />
										<line x1="21" y1="21" x2="16.65" y2="16.65" />
									</svg>
									<input
										class="search-input"
										type="search"
										placeholder={$i18n.t('game.searchAchievement')}
										aria-label={$i18n.t('game.searchAchievement')}
										bind:value={search}
									/>
									{#if search}
										<button
											type="button"
											class="search-clear"
											aria-label={$i18n.t('button.close')}
											onclick={() => (search = '')}
										>
											×
										</button>
									{/if}
									<span class="search-count tabular-nums"
										>{filteredCount} / {visibleTotalCount}</span
									>
								</div>

								<div class="markers-wrap" data-markers-popover>
									<button
										type="button"
										class="control-pill"
										class:active={activeAchTagFilter !== 'all'}
										aria-haspopup="menu"
										aria-expanded={markersMenuOpen}
										onclick={() => (markersMenuOpen = !markersMenuOpen)}
									>
										<span>
											{activeAchTagFilter === 'all'
												? $i18n.t('game.tag.markers')
												: tagLabels[activeAchTagFilter]}
										</span>
										<svg
											class="chevron-icon"
											class:is-open={markersMenuOpen}
											width="11"
											height="11"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2.4"
											aria-hidden="true"
										>
											<polyline points="6 9 12 15 18 9" />
										</svg>
									</button>

									{#if markersMenuOpen}
										<div class="popover-menu" role="menu">
											{#each ACHIEVEMENT_TAG_KEYS as tagKey (tagKey)}
												{@const active = activeAchTagFilter === tagKey}
												<button
													type="button"
													role="menuitemradio"
													aria-checked={active}
													class="popover-menu-item"
													class:active
													onclick={() => {
														activeAchTagFilter = active ? 'all' : tagKey;
														markersMenuOpen = false;
													}}
												>
													<span>{tagLabels[tagKey]}</span>
													<span class="popover-menu-count tabular-nums"
														>{achTagStats.total[tagKey]}</span
													>
												</button>
											{/each}
											{#if activeAchTagFilter !== 'all'}
												<div class="popover-menu-sep" role="separator"></div>
												<button
													type="button"
													role="menuitem"
													class="popover-menu-item is-muted"
													onclick={() => {
														activeAchTagFilter = 'all';
														markersMenuOpen = false;
													}}
												>
													<span>{$i18n.t('game.clearFilters')}</span>
												</button>
											{/if}
										</div>
									{/if}
								</div>

								<div class="sort-group">
									<div class="sort-select-wrap">
										<select
											class="sort-select"
											aria-label={$i18n.t('games.sort.label')}
											bind:value={sort}
										>
											<option value="rarity">{$i18n.t('game.sort.rarity')}</option>
											<option value="date">{$i18n.t('game.sort.date')}</option>
											<option value="name">{$i18n.t('game.sort.name')}</option>
										</select>
										<svg
											class="sort-chevron"
											width="11"
											height="11"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2.4"
											aria-hidden="true"
										>
											<polyline points="6 9 12 15 18 9" />
										</svg>
									</div>

									<button
										type="button"
										class="order-btn"
										onclick={() => (sortOrder = sortOrder === 'asc' ? 'desc' : 'asc')}
										aria-label={sortOrder === 'asc'
											? $i18n.t('game.sort.asc')
											: $i18n.t('game.sort.desc')}
										title={sortOrder === 'asc'
											? $i18n.t('game.sort.asc')
											: $i18n.t('game.sort.desc')}
									>
										{#if sortOrder === 'asc'}
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2.3"
												aria-hidden="true"
											>
												<path d="M12 19V5M5 12l7-7 7 7" />
											</svg>
										{:else}
											<svg
												width="13"
												height="13"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2.3"
												aria-hidden="true"
											>
												<path d="M12 5v14M5 12l7 7 7-7" />
											</svg>
										{/if}
									</button>
								</div>
							</div>
						</header>

						{#if loading}
							<div class="state-msg">{$i18n.t('game.loading')}</div>
						{:else if filteredCount === 0}
							<div class="empty-state">
								<p>{$i18n.t('game.noAchievementFound')}</p>
								{#if hasActiveFilter}
									<button type="button" class="clear-filters-btn" onclick={clearAllFilters}>
										{$i18n.t('game.clearFilters')}
									</button>
								{/if}
							</div>
						{:else if hasSets}
							<div class="ach-sections">
								{#each visibleSectionsCapped as section (section.id)}
									{#if section.renderedAchievements.length > 0}
										<section class="ach-set-section">
											<header class="ach-set-header">
												<div class="ach-set-title-group">
													<h2 class="ach-set-title">{section.title}</h2>
													{#if section.isDlc}
														<span class="set-meta-tag">{$i18n.t('game.dlcBadge')}</span>
													{/if}
													{#if section.archived}
														<span class="set-meta-tag">{$i18n.t('game.archived')}</span>
													{/if}
												</div>
												<div class="ach-set-progress">
													<span class="ach-set-stats tabular-nums">
														{section.unlocked} / {section.total} ({section.displayPct}%)
													</span>
													<div class="ach-set-bar-track" aria-hidden="true">
														<div
															class="ach-set-bar-fill"
															class:is-gold={section.total > 0 &&
																section.unlocked === section.total}
															style:width="{section.pct}%"
														></div>
													</div>
												</div>
											</header>
											<div class="ach-grid">
												{#each section.renderedAchievements as ach (ach.key)}
													{@render achCard(ach, Boolean(ach.archived || section.archived))}
												{/each}
											</div>
										</section>
									{/if}
								{/each}
							</div>
							{#if hasMoreAchievements}
								<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
							{/if}
						{:else}
							<div class="ach-grid">
								{#each flatVisible as item (item.ach.key)}
									{@render achCard(item.ach, item.isArchived)}
								{/each}
							</div>
							{#if hasMoreAchievements}
								<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
							{/if}
						{/if}
					{/if}
				</div>
			</section>
		</div>

		{#if exportNotice}
			<div
				class="export-toast"
				class:is-error={exportNotice.type === 'error'}
				role="status"
				aria-live="polite"
			>
				{#if exportNotice.type === 'error'}
					<svg
						width="15"
						height="15"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.2"
						aria-hidden="true"
					>
						<circle cx="12" cy="12" r="10" />
						<line x1="12" y1="8" x2="12" y2="12" />
						<line x1="12" y1="16" x2="12.01" y2="16" />
					</svg>
				{:else}
					<svg
						width="15"
						height="15"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.4"
						aria-hidden="true"
					>
						<polyline points="20 6 9 17 4 12" />
					</svg>
				{/if}
				<span class="export-toast-msg">{exportNotice.message}</span>
				<button
					type="button"
					class="export-toast-close"
					aria-label={$i18n.t('button.close')}
					onclick={() => (exportNotice = null)}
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
	</div>
{/if}

<style>
	.not-found,
	.state-msg,
	.empty-state {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 12px;
		color: var(--text-muted);
		font-size: 13.5px;
		padding: 64px 24px;
	}

	.not-found {
		min-height: 60vh;
		padding-top: calc(var(--topbar-clearance) + 64px);
	}

	.game-page {
		width: 100%;
		flex: 1 0 auto;
		display: flex;
		flex-direction: column;
		background: var(--bg-base);
		padding-bottom: 72px;
		min-width: 0;
	}

	/* ── Sticky Action Bar (Below Bento Strip) ── */
	.game-action-bar {
		position: sticky;
		top: 66px;
		z-index: 35;
		background: var(--bg-floating);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-floating);
		padding: 8px 12px;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
		min-width: 0;
		max-width: 100%;
	}

	.game-action-bar:has([aria-expanded='true']) {
		z-index: 65;
	}

	.action-bar-left,
	.action-bar-right {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		min-width: 0;
	}

	.action-bar-right {
		margin-left: auto;
	}

	@media (max-width: 560px) {
		.action-bar-right {
			margin-left: 0;
		}
	}

	.action-pill {
		height: 34px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		font-size: 12.5px;
		font-weight: 500;
		white-space: nowrap;
		cursor: pointer;
		transition:
			background var(--dur-fast, 160ms) var(--ease-out),
			color var(--dur-fast, 160ms) var(--ease-out),
			border-color var(--dur-fast, 160ms) var(--ease-out),
			box-shadow var(--dur-fast, 160ms) var(--ease-out),
			transform var(--dur-fast, 160ms) var(--ease-out);
	}

	.action-pill:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	.action-pill:active {
		transform: scale(0.98);
	}

	.action-pill.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
		box-shadow: 0 0 14px var(--accent-glow, transparent);
		font-weight: 600;
	}

	.action-pill.is-favorite.active svg {
		animation: heartPop var(--dur-med, 260ms) var(--ease-spring, var(--ease-out));
	}

	.chevron-icon {
		transition: transform var(--dur-fast, 160ms) var(--ease-out);
	}

	.chevron-icon.is-open {
		transform: rotate(180deg);
	}

	.action-dropdown-wrap {
		position: relative;
	}

	.action-nav-pill {
		display: inline-flex;
		align-items: center;
		height: 34px;
		padding: 0 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
	}

	.action-nav-step {
		width: 26px;
		height: 26px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out),
			transform var(--dur-fast, 140ms) var(--ease-out);
	}

	.action-nav-step:hover:not(:disabled) {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.action-nav-step:active:not(:disabled) {
		transform: scale(0.92);
	}

	.action-nav-step:disabled {
		opacity: 0.3;
		cursor: default;
	}

	.action-nav-count {
		padding: 0 7px;
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	@keyframes heartPop {
		0% {
			transform: scale(1);
		}
		45% {
			transform: scale(1.24);
		}
		100% {
			transform: scale(1);
		}
	}

	@keyframes tabIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes menuIn {
		from {
			opacity: 0;
			transform: translateY(-6px) scale(0.96);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@keyframes drawerIn {
		from {
			opacity: 0;
			transform: translateY(-6px) scale(0.985);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@keyframes toastIn {
		from {
			opacity: 0;
			transform: translateY(14px) scale(0.96);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	/* ── Hero Discrete Metadata & Editable Collection Pills ── */
	.hero-pills-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	.meta-pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 26px;
		padding: 0 11px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
	}

	.meta-pill.is-platform {
		color: var(--text-primary);
		font-weight: 600;
	}

	.meta-pill.is-collection {
		padding-right: 6px;
		color: var(--text-primary);
	}

	.meta-pill-remove {
		width: 16px;
		height: 16px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-muted);
		font-size: 13px;
		line-height: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.meta-pill-remove:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.meta-pill-add {
		width: 26px;
		height: 26px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating);
		color: var(--text-secondary);
		font-size: 15px;
		line-height: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.meta-pill-add:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.tag-inline-form {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		height: 26px;
		padding: 0 4px 0 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-base);
		border: 1px solid var(--border-hover);
		transform-origin: left center;
		animation: menuIn var(--dur-fast, 160ms) var(--ease-out);
	}

	.tag-inline-input {
		width: 132px;
		background: transparent;
		border: none;
		outline: none;
		color: var(--text-primary);
		font-size: 11.5px;
	}

	.tag-inline-input::placeholder {
		color: var(--text-muted);
	}

	.tag-inline-btn {
		width: 18px;
		height: 18px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 13px;
		line-height: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
	}

	.tag-inline-btn.is-confirm {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 700;
	}

	.tag-inline-btn:hover:not(.is-confirm) {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	/* ── Main Content Container ── */
	.page-body {
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: 8px var(--page-gutter) 0;
		display: flex;
		flex-direction: column;
		gap: 28px;
		min-width: 0;
	}

	/* ── Bento Strip (2 Equal Columns) ── */
	.bento-strip {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 16px;
	}

	@media (max-width: 900px) {
		.bento-strip {
			grid-template-columns: 1fr;
		}
	}

	/* Card 1: Progression globale */
	.platinum-badge {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 24px;
		padding: 0 10px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--gold) 12%, transparent);
		border: 1px solid color-mix(in srgb, var(--gold) 30%, transparent);
		color: var(--gold);
		font-size: 11px;
		font-weight: 600;
	}

	.progress-card-content {
		display: flex;
		flex-direction: column;
		gap: 14px;
		flex: 1;
	}

	.progress-headline {
		display: flex;
		align-items: baseline;
		gap: 10px;
		font-size: 28px;
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--text-primary);
	}

	.progress-headline.is-gold {
		color: var(--gold);
	}

	.progress-sep {
		color: var(--text-muted);
		font-size: 20px;
		font-weight: 500;
	}

	.progress-bars-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.progress-bar-group {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.progress-bar-meta {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		font-size: 12px;
	}

	.progress-bar-label {
		color: var(--text-secondary);
		font-weight: 500;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.progress-bar-val {
		color: var(--text-primary);
		font-weight: 600;
		white-space: nowrap;
		flex-shrink: 0;
	}

	.progress-bar-val.is-gold {
		color: var(--gold);
	}

	.progress-track {
		width: 100%;
		height: 5px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.progress-fill {
		height: 100%;
		border-radius: inherit;
		background: var(--accent);
		transition: width var(--dur-slow, 350ms) var(--ease-out);
	}

	.progress-fill.is-gold {
		background: var(--gold);
	}

	.progress-counters-row {
		margin-top: auto;
		padding-top: 14px;
		border-top: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	.counter-chip {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 26px;
		padding: 0 10px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.counter-chip.is-muted {
		color: var(--text-muted);
	}

	.counter-chip:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.counter-chip.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
		font-weight: 600;
	}

	.counter-chip-num {
		font-size: 11px;
		opacity: 0.78;
	}

	.counter-chip.active .counter-chip-num {
		color: color-mix(in srgb, var(--active-text) 78%, transparent);
		opacity: 1;
	}

	/* Card 2: Temps & HLTB */
	.card-icon-btn {
		width: 28px;
		height: 28px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.card-icon-btn.is-sm {
		width: 24px;
		height: 24px;
		border-color: transparent;
	}

	.card-icon-btn:hover:not(:disabled) {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.card-icon-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
	}

	.card-icon-btn:disabled {
		opacity: 0.45;
		cursor: default;
	}

	.card-icon-btn.is-spinning svg {
		animation: spin 0.9s linear infinite;
	}

	@keyframes spin {
		from {
			transform: rotate(0deg);
		}
		to {
			transform: rotate(360deg);
		}
	}

	.time-card-content {
		display: flex;
		flex-direction: column;
		gap: 16px;
		flex: 1;
	}

	.time-primary-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 16px;
	}

	.hltb-row {
		margin-top: auto;
		padding-top: 14px;
		border-top: 1px solid var(--border-subtle);
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 12px;
	}

	.metric-cell {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.metric-label {
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.metric-value-row {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.metric-value-lg {
		font-size: 22px;
		font-weight: 700;
		letter-spacing: -0.02em;
		color: var(--text-primary);
		line-height: 1.15;
	}

	.metric-value-lg.is-gold {
		color: var(--gold);
	}

	.metric-value-sm {
		font-size: 15px;
		font-weight: 700;
		color: var(--text-primary);
	}

	.telemetry-editor {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 10px;
		padding: 10px 12px;
		border-radius: var(--radius-md);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		animation: drawerIn var(--dur-med, 220ms) var(--ease-out);
	}

	.telemetry-editor.is-column {
		flex-direction: column;
		align-items: stretch;
	}

	.telemetry-pt-inputs {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.telemetry-hltb-fields {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(84px, 1fr));
		gap: 8px;
	}

	.telemetry-field {
		display: flex;
		flex-direction: column;
		gap: 4px;
		font-size: 11px;
		color: var(--text-secondary);
		min-width: 0;
	}

	.telemetry-input {
		width: 100%;
		min-width: 56px;
		height: 30px;
		padding: 0 8px;
		border-radius: 8px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: 12.5px;
		outline: none;
		transition: border-color var(--dur-fast, 140ms) var(--ease-out);
	}

	.telemetry-pt-inputs .telemetry-input {
		width: 64px;
	}

	.telemetry-input:focus {
		border-color: var(--accent-border, var(--border-hover));
	}

	.telemetry-unit {
		font-size: 12px;
		color: var(--text-muted);
	}

	.telemetry-actions {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 6px;
	}

	.telemetry-btn {
		height: 28px;
		padding: 0 12px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
	}

	.telemetry-btn:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.telemetry-btn.is-primary {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
	}

	/* ── Achievements & Map Section ── */
	.achievements-section {
		display: flex;
		flex-direction: column;
		gap: 16px;
		min-width: 0;
	}

	.view-panel {
		display: flex;
		flex-direction: column;
		gap: 16px;
		min-width: 0;
		animation: tabIn 70ms var(--ease-out);
	}

	.load-more-sentinel {
		width: 100%;
		height: 1px;
		pointer-events: none;
	}

	.sets-strip {
		display: flex;
		align-items: center;
		min-width: 0;
	}

	.map-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.ach-controls-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.ach-controls-left,
	.ach-controls-right {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px;
		min-width: 0;
		max-width: 100%;
	}

	.ach-controls-right {
		margin-left: auto;
	}

	@media (max-width: 960px) {
		.ach-controls-right {
			margin-left: 0;
		}
	}

	.eye-pill,
	.control-pill {
		height: 36px;
		padding: 0 13px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		gap: 7px;
		font-size: 12.5px;
		font-weight: 500;
		white-space: nowrap;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.eye-pill:hover,
	.control-pill:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.eye-pill.active,
	.control-pill.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
		font-weight: 600;
	}

	.search-wrap {
		height: 36px;
		flex: 1 1 200px;
		min-width: 160px;
		max-width: 300px;
		display: inline-flex;
		align-items: center;
		gap: 8px;
		padding: 0 12px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		transition: border-color 0.14s var(--ease-out);
	}

	.search-wrap:focus-within {
		border-color: var(--accent-border, var(--border-hover));
	}

	.search-input {
		flex: 1;
		min-width: 0;
		background: transparent;
		border: none;
		outline: none;
		color: var(--text-primary);
		font-size: 12.5px;
	}

	.search-input::placeholder {
		color: var(--text-muted);
	}

	.search-input::-webkit-search-cancel-button {
		display: none;
	}

	.search-clear {
		background: transparent;
		border: none;
		color: var(--text-muted);
		font-size: 15px;
		line-height: 1;
		cursor: pointer;
		padding: 0 2px;
	}

	.search-clear:hover {
		color: var(--text-primary);
	}

	.search-count {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
		white-space: nowrap;
	}

	.markers-wrap {
		position: relative;
	}

	/* Shared Floating Popover Menu */
	.popover-menu {
		position: absolute;
		top: calc(100% + 6px);
		right: 0;
		min-width: 192px;
		max-width: calc(100vw - 32px);
		padding: 5px;
		border-radius: 12px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-hover);
		box-shadow: var(--shadow-modal);
		display: flex;
		flex-direction: column;
		gap: 2px;
		z-index: 60;
		transform-origin: top right;
		animation: menuIn var(--dur-fast, 160ms) var(--ease-out);
	}

	:global([data-theme='light']) .popover-menu {
		background: var(--bg-surface);
	}

	.popover-menu.is-left {
		left: 0;
		right: auto;
		transform-origin: top left;
	}

	.popover-menu-item {
		width: 100%;
		padding: 7px 10px;
		border-radius: 8px;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 12.5px;
		font-weight: 500;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		text-align: left;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out);
	}

	.popover-menu-item:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.popover-menu-item.active {
		background: var(--accent-soft, var(--surface-hover));
		color: var(--accent);
		font-weight: 600;
	}

	.popover-menu-item.is-muted {
		color: var(--text-muted);
	}

	.popover-menu-count {
		font-size: 11px;
		color: var(--text-muted);
	}

	.popover-menu-sep {
		height: 1px;
		background: var(--border-subtle);
		margin: 4px 6px;
	}

	.sort-group {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.sort-select-wrap {
		position: relative;
		display: inline-flex;
		align-items: center;
	}

	.sort-select {
		height: 36px;
		padding: 0 30px 0 13px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: 12.5px;
		font-weight: 500;
		cursor: pointer;
		outline: none;
		appearance: none;
		-webkit-appearance: none;
		transition: border-color var(--dur-fast, 140ms) var(--ease-out);
	}

	.sort-chevron {
		position: absolute;
		right: 11px;
		color: var(--text-muted);
		pointer-events: none;
	}

	.sort-select:hover {
		border-color: var(--border-hover);
	}

	.sort-select:focus {
		border-color: var(--accent-border, var(--border-hover));
	}

	.sort-select option {
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.order-btn {
		width: 36px;
		height: 36px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.order-btn:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	/* ── Achievements 2-Column Grid ── */
	.ach-sections {
		display: flex;
		flex-direction: column;
		gap: 28px;
	}

	.ach-set-section {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.ach-set-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
		padding-bottom: 10px;
		border-bottom: 1px solid var(--border-subtle);
	}

	.ach-set-title-group {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px;
		min-width: 0;
	}

	.ach-set-title {
		margin: 0;
		font-size: 14px;
		font-weight: 700;
		color: var(--text-primary);
	}

	.set-meta-tag {
		font-size: 10px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		padding: 2px 7px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
	}

	.ach-set-progress {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-shrink: 0;
	}

	.ach-set-stats {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.ach-set-bar-track {
		width: 96px;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.ach-set-bar-fill {
		height: 100%;
		border-radius: inherit;
		background: var(--accent);
		transition: width var(--dur-slow, 350ms) var(--ease-out);
	}

	.ach-set-bar-fill.is-gold {
		background: var(--gold);
	}

	.ach-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 12px;
		align-items: start;
	}

	@media (max-width: 900px) {
		.ach-grid {
			grid-template-columns: 1fr;
		}
	}

	.clear-filters-btn {
		height: 34px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			border-color var(--dur-fast, 140ms) var(--ease-out);
	}

	.clear-filters-btn:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	/* ── Export Toast ── */
	.export-toast {
		position: fixed;
		right: 24px;
		bottom: 24px;
		z-index: 250;
		max-width: min(420px, calc(100vw - 32px));
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 10px 14px;
		border-radius: 12px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-hover);
		color: var(--text-primary);
		box-shadow: var(--shadow-modal);
		font-size: 12.5px;
		font-weight: 600;
		animation: toastIn var(--dur-med, 240ms) var(--ease-spring, var(--ease-out));
	}

	:global([data-theme='light']) .export-toast {
		background: var(--bg-surface);
	}

	.export-toast svg:first-child {
		color: var(--status-ok);
		flex-shrink: 0;
	}

	.export-toast.is-error svg:first-child {
		color: var(--status-err);
	}

	.export-toast-msg {
		flex: 1;
		min-width: 0;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
		overflow-wrap: anywhere;
	}

	.export-toast-close {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		background: transparent;
		border: none;
		color: var(--text-muted);
		cursor: pointer;
		padding: 2px;
		border-radius: 6px;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out);
	}

	.export-toast-close:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	@media (prefers-reduced-motion: reduce) {
		.action-pill,
		.action-nav-step,
		.chevron-icon,
		.meta-pill-remove,
		.meta-pill-add,
		.progress-fill,
		.counter-chip,
		.card-icon-btn,
		.telemetry-input,
		.eye-pill,
		.control-pill,
		.search-wrap,
		.popover-menu-item,
		.sort-select,
		.order-btn,
		.ach-set-bar-fill,
		.clear-filters-btn,
		.export-toast-close {
			transition: none;
		}

		.action-pill:hover,
		.action-pill:active,
		.action-nav-step:active {
			transform: none;
		}

		.action-pill.is-favorite.active svg,
		.tag-inline-form,
		.card-icon-btn.is-spinning svg,
		.telemetry-editor,
		.view-panel,
		.popover-menu,
		.export-toast {
			animation: none;
		}
	}
</style>
