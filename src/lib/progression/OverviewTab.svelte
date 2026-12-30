<script lang="ts">
	// src/lib/progression/OverviewTab.svelte
	import { onDestroy, onMount, tick } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { SvelteDate, SvelteMap, SvelteSet } from 'svelte/reactivity';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import {
		games,
		computeGameProgress,
		getGameIconUrl,
		getRarityCssVar,
		getRarityTier7,
		totalUnlockedAchievements,
		totalCompletedGames,
		totalPlaytimeSeconds,
		formatPlaytime,
		profileRank,
		type Achievement,
		type Game,
		type GameProgressSummary,
		type RarityTier7
	} from '$lib/stores/Games.js';
	import { customArtwork, getGameCoverCandidates } from '$lib/stores/customArtwork.js';
	import { steamUser } from '$lib/stores/user.js';
	import { settings } from '$lib/stores/settings.js';
	import { settingsOpen } from '$lib/stores/ui.js';
	import { i18n } from '$lib/stores/i18n.js';
	import { getContrastTextForBg } from '$lib/utils/achievementHelpers.js';

	interface ShowcaseAchievementRef {
		game_id: string;
		ach_key: string;
	}

	interface ProfileShowcase {
		games: string[];
		achievements: ShowcaseAchievementRef[];
	}

	interface ShowcaseGameItem {
		game: Game;
		progress: GameProgressSummary;
	}

	interface ShowcaseAchievementItem {
		game: Game;
		ach: Achievement;
		achKey: string;
		rarityValue: number;
	}

	type ShowcasePickerState = {
		kind: 'game' | 'achievement';
		slotIndex: number;
	} | null;

	const SHOWCASE_SLOTS = [0, 1, 2] as const;
	const MAX_PICKER_ACHIEVEMENTS = 150;

	const RARITY_HEX: Record<RarityTier7, string> = {
		mythic: '#ff6b81',
		legendary: '#facc15',
		epic: '#c084fc',
		'very-rare': '#fb923c',
		rare: '#38bdf8',
		uncommon: '#4ade80',
		common: '#a1a1aa'
	};

	let gameProgressList = $derived(
		$games.map((game) => ({
			game,
			progress: computeGameProgress(game.achievements ?? [], game.achievement_groups)
		}))
	);

	let totalPossibleAchievements = $derived(
		gameProgressList.reduce(
			(acc, { game, progress }) =>
				acc + (game.achievements?.length ? progress.totalAll : game.achievements_total || 0),
			0
		)
	);

	let globalCompletionRate = $derived(
		totalPossibleAchievements > 0
			? Math.round(($totalUnlockedAchievements / totalPossibleAchievements) * 10000) / 100
			: 0
	);

	let isGlobalComplete = $derived(totalPossibleAchievements > 0 && globalCompletionRate >= 100);

	let gameBreakdownCounts = $derived.by(() => {
		let completed = 0;
		let inProgress = 0;
		let unstarted = 0;
		for (const { progress } of gameProgressList) {
			if (progress.isPlatinum) {
				completed++;
			} else if (progress.unlockedAll > 0) {
				inProgress++;
			} else {
				unstarted++;
			}
		}
		const total = Math.max(1, completed + inProgress + unstarted);
		return {
			completed,
			inProgress,
			unstarted,
			completedPct: (completed / total) * 100,
			inProgressPct: (inProgress / total) * 100,
			unstartedPct: (unstarted / total) * 100
		};
	});

	let allUnlockedTimestamps = $derived.by(() => {
		const timestamps: number[] = [];
		for (const { progress } of gameProgressList) {
			for (const section of progress.sections) {
				for (const ach of section.achievements) {
					if (ach.unlocked && ach.unlocked_time && ach.unlocked_time > 0) {
						timestamps.push(ach.unlocked_time);
					}
				}
			}
		}
		return timestamps;
	});

	let paceStats = $derived.by(() => {
		const now = new SvelteDate();
		const todayStart = new SvelteDate(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0, 0);
		const dayMs = 86_400_000;
		const last7StartMs = todayStart.getTime() - 6 * dayMs;
		const last7EndMs = todayStart.getTime() + dayMs;
		const prev7StartMs = last7StartMs - 7 * dayMs;

		const buckets: { date: SvelteDate; label: string; count: number }[] = [];
		for (let i = 6; i >= 0; i--) {
			const d = new SvelteDate(todayStart.getTime() - i * dayMs);
			buckets.push({
				date: d,
				label: d.toLocaleDateString($i18n.locale, {
					weekday: 'short',
					day: 'numeric',
					month: 'short'
				}),
				count: 0
			});
		}

		let last7Total = 0;
		let prev7Total = 0;

		for (const ts of allUnlockedTimestamps) {
			const ms = ts * 1000;
			if (ms >= last7StartMs && ms < last7EndMs) {
				last7Total++;
				const idx = Math.floor((ms - last7StartMs) / dayMs);
				if (idx >= 0 && idx < 7) {
					buckets[idx].count++;
				}
			} else if (ms >= prev7StartMs && ms < last7StartMs) {
				prev7Total++;
			}
		}

		const maxBucket = Math.max(...buckets.map((b) => b.count), 1);
		const delta = last7Total - prev7Total;

		return {
			buckets,
			maxBucket,
			last7Total,
			prev7Total,
			delta
		};
	});

	// --- Profile Showcase state ---
	let profileShowcase = $state<ProfileShowcase>({ games: [], achievements: [] });
	let hasUserMutatedShowcase = false;
	let showcaseSaving = $state(false);
	let isExportingPng = $state(false);
	let showcaseToast = $state('');
	let showcaseToastTimer: ReturnType<typeof setTimeout> | null = null;

	let pickerState = $state<ShowcasePickerState>(null);
	let pickerSearch = $state('');
	let pickerModalEl = $state<HTMLDivElement | undefined>(undefined);
	let pickerSearchInputEl = $state<HTMLInputElement | undefined>(undefined);
	let lastPickerTriggerEl: HTMLElement | null = null;
	const failedImages = new SvelteSet<string>();

	function normalizeShowcase(raw: Partial<ProfileShowcase> | null | undefined): ProfileShowcase {
		const gamesList: string[] = [];
		const seenGames = new SvelteSet<string>();
		for (const rawId of raw?.games ?? []) {
			const id = typeof rawId === 'string' ? rawId.trim() : '';
			if (!id || seenGames.has(id)) continue;
			seenGames.add(id);
			gamesList.push(id);
			if (gamesList.length >= 3) break;
		}

		const achList: ShowcaseAchievementRef[] = [];
		const seenAchs = new SvelteSet<string>();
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

	onMount(() => {
		let cancelled = false;
		void (async () => {
			try {
				const loaded = await invoke<ProfileShowcase>('get_profile_showcase');
				if (cancelled || hasUserMutatedShowcase) return;
				profileShowcase = normalizeShowcase(loaded);
			} catch (err) {
				console.error('Failed to load profile showcase:', err);
			}
		})();
		return () => {
			cancelled = true;
		};
	});

	onDestroy(() => {
		if (showcaseToastTimer !== null) {
			clearTimeout(showcaseToastTimer);
			showcaseToastTimer = null;
		}
	});

	function showShowcaseToast(message: string) {
		showcaseToast = message;
		if (showcaseToastTimer !== null) {
			clearTimeout(showcaseToastTimer);
		}
		showcaseToastTimer = setTimeout(() => {
			showcaseToast = '';
			showcaseToastTimer = null;
		}, 3500);
	}

	function parseRarityValue(raw?: string | null): number {
		const n = parseFloat(raw ?? '');
		return Number.isFinite(n) && n > 0 ? n : 100;
	}

	function formatRarityPct(raw?: string | null): string {
		const n = parseFloat(raw ?? '');
		if (!Number.isFinite(n) || n <= 0) return '—';
		return n < 0.1 ? `${n.toFixed(2)}%` : `${n.toFixed(1)}%`;
	}

	function getInitials(label: string): string {
		const words = label.trim().split(/\s+/).filter(Boolean);
		if (words.length === 0) return '?';
		if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
		return `${words[0][0]}${words[1][0]}`.toUpperCase();
	}

	function getBestCoverImage(game: Game): string | null {
		const candidates = getGameCoverCandidates(game, $customArtwork[game.id]);
		for (const url of candidates) {
			if (!failedImages.has(url)) return url;
		}
		return null;
	}

	function getBestGameThumb(game: Game): string | null {
		const raw = [
			game.steamgrid_icon_url?.trim(),
			game.game_icon?.trim() ? getGameIconUrl(game) : '',
			...getGameCoverCandidates(game, $customArtwork[game.id])
		].filter((u): u is string => Boolean(u));
		for (const url of raw) {
			if (!failedImages.has(url)) return url;
		}
		return null;
	}

	let platinumGameItems = $derived.by<ShowcaseGameItem[]>(() =>
		gameProgressList
			.filter((item) => item.progress.isPlatinum)
			.sort((a, b) => a.game.name.localeCompare(b.game.name))
	);

	let unlockedAchievementsByRarity = $derived.by<ShowcaseAchievementItem[]>(() => {
		const seen = new SvelteSet<string>();
		const items: ShowcaseAchievementItem[] = [];
		for (const { game, progress } of gameProgressList) {
			for (const section of progress.sections) {
				for (const ach of section.achievements) {
					if (!ach.unlocked) continue;
					const achKey = (ach.key || ach.name).trim();
					if (!achKey) continue;
					const dedupId = `${game.id}:${achKey.toLowerCase()}`;
					if (seen.has(dedupId)) continue;
					seen.add(dedupId);
					items.push({
						game,
						ach,
						achKey,
						rarityValue: parseRarityValue(ach.completionpercentage)
					});
				}
			}
		}
		return items.sort((a, b) => {
			if (a.rarityValue !== b.rarityValue) return a.rarityValue - b.rarityValue;
			return (b.ach.unlocked_time ?? 0) - (a.ach.unlocked_time ?? 0);
		});
	});

	let validShowcaseGames = $derived.by<ShowcaseGameItem[]>(() => {
		const byId = new SvelteMap<string, ShowcaseGameItem>();
		for (const item of platinumGameItems) {
			byId.set(item.game.id, item);
		}
		const resolved: ShowcaseGameItem[] = [];
		for (const gameId of profileShowcase.games) {
			const match = byId.get(gameId);
			if (match) resolved.push(match);
			if (resolved.length >= 3) break;
		}
		return resolved;
	});

	let validShowcaseAchievements = $derived.by<ShowcaseAchievementItem[]>(() => {
		const byGameId = new SvelteMap<string, ShowcaseGameItem>();
		for (const entry of gameProgressList) {
			byGameId.set(entry.game.id, entry);
		}
		const resolved: ShowcaseAchievementItem[] = [];
		const seen = new SvelteSet<string>();

		for (const ref of profileShowcase.achievements) {
			const entry = byGameId.get(ref.game_id);
			if (!entry) continue;
			const targetKey = ref.ach_key.trim().toLowerCase();
			if (!targetKey) continue;

			const sectionPool = entry.progress.sections.flatMap((s) => s.achievements);
			const matchAch =
				sectionPool.find(
					(a) =>
						a.unlocked &&
						((a.key || a.name).toLowerCase() === targetKey || a.name.toLowerCase() === targetKey)
				) ??
				(entry.game.achievements ?? []).find(
					(a) =>
						a.unlocked &&
						((a.key || a.name).toLowerCase() === targetKey || a.name.toLowerCase() === targetKey)
				);

			if (!matchAch) continue;
			const achKey = matchAch.key || matchAch.name;
			const dedupKey = `${entry.game.id}:${achKey.toLowerCase()}`;
			if (seen.has(dedupKey)) continue;
			seen.add(dedupKey);

			resolved.push({
				game: entry.game,
				ach: matchAch,
				achKey,
				rarityValue: parseRarityValue(matchAch.completionpercentage)
			});
			if (resolved.length >= 3) break;
		}

		return resolved;
	});

	let filteredPickerGames = $derived.by(() => {
		const query = pickerSearch.trim().toLowerCase();
		if (!query) return platinumGameItems;
		return platinumGameItems.filter((item) => item.game.name.toLowerCase().includes(query));
	});

	let filteredPickerAchievements = $derived.by(() => {
		const query = pickerSearch.trim().toLowerCase();
		const list = !query
			? unlockedAchievementsByRarity
			: unlockedAchievementsByRarity.filter(
					(item) =>
						item.ach.name.toLowerCase().includes(query) ||
						item.game.name.toLowerCase().includes(query) ||
						(item.ach.desc && item.ach.desc.toLowerCase().includes(query))
				);
		return list.slice(0, MAX_PICKER_ACHIEVEMENTS);
	});

	function isSameAchRef(a: ShowcaseAchievementRef, gameId: string, achKey: string): boolean {
		return a.game_id === gameId && a.ach_key.toLowerCase() === achKey.toLowerCase();
	}

	async function persistShowcase(next: ProfileShowcase) {
		hasUserMutatedShowcase = true;
		const normalized = normalizeShowcase(next);
		profileShowcase = normalized;
		showcaseSaving = true;
		try {
			const saved = await invoke<ProfileShowcase>('set_profile_showcase', { showcase: normalized });
			profileShowcase = normalizeShowcase(saved);
		} catch (err) {
			console.error('Failed to save profile showcase:', err);
		} finally {
			showcaseSaving = false;
		}
	}

	function openGamePicker(slotIndex: number) {
		lastPickerTriggerEl =
			document.activeElement instanceof HTMLElement ? document.activeElement : null;
		pickerSearch = '';
		pickerState = { kind: 'game', slotIndex };
		void tick().then(() => {
			if (pickerSearchInputEl) pickerSearchInputEl.focus();
			else pickerModalEl?.focus();
		});
	}

	function openAchPicker(slotIndex: number) {
		lastPickerTriggerEl =
			document.activeElement instanceof HTMLElement ? document.activeElement : null;
		pickerSearch = '';
		pickerState = { kind: 'achievement', slotIndex };
		void tick().then(() => {
			if (pickerSearchInputEl) pickerSearchInputEl.focus();
			else pickerModalEl?.focus();
		});
	}

	function closePicker() {
		pickerState = null;
		pickerSearch = '';
		const trigger = lastPickerTriggerEl;
		lastPickerTriggerEl = null;
		void tick().then(() => {
			trigger?.focus();
		});
	}

	function handleWindowKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && pickerState && !$settingsOpen) {
			event.preventDefault();
			closePicker();
		}
	}

	async function selectGameForSlot(gameId: string) {
		if (!pickerState || pickerState.kind !== 'game') return;
		const slotIndex = pickerState.slotIndex;
		const currentIds = validShowcaseGames.map((item) => item.game.id);
		const filteredOther = currentIds.filter((id, idx) => idx === slotIndex || id !== gameId);
		const nextIds = [...filteredOther];
		if (slotIndex < nextIds.length) {
			nextIds[slotIndex] = gameId;
		} else {
			nextIds.push(gameId);
		}
		const currentAchs: ShowcaseAchievementRef[] = validShowcaseAchievements.map((item) => ({
			game_id: item.game.id,
			ach_key: item.achKey
		}));
		closePicker();
		await persistShowcase({ games: nextIds, achievements: currentAchs });
	}

	async function removeGameSlot(slotIndex: number) {
		const nextIds = validShowcaseGames
			.filter((_, idx) => idx !== slotIndex)
			.map((item) => item.game.id);
		const currentAchs: ShowcaseAchievementRef[] = validShowcaseAchievements.map((item) => ({
			game_id: item.game.id,
			ach_key: item.achKey
		}));
		await persistShowcase({ games: nextIds, achievements: currentAchs });
	}

	async function selectAchForSlot(item: ShowcaseAchievementItem) {
		if (!pickerState || pickerState.kind !== 'achievement') return;
		const slotIndex = pickerState.slotIndex;
		const currentIds = validShowcaseGames.map((g) => g.game.id);
		const newRef: ShowcaseAchievementRef = {
			game_id: item.game.id,
			ach_key: item.achKey
		};
		const currentAchs: ShowcaseAchievementRef[] = validShowcaseAchievements.map((entry) => ({
			game_id: entry.game.id,
			ach_key: entry.achKey
		}));
		const nextAchs = currentAchs.filter(
			(ref, idx) => idx === slotIndex || !isSameAchRef(ref, newRef.game_id, newRef.ach_key)
		);
		if (slotIndex < nextAchs.length) {
			nextAchs[slotIndex] = newRef;
		} else {
			nextAchs.push(newRef);
		}
		closePicker();
		await persistShowcase({ games: currentIds, achievements: nextAchs });
	}

	async function removeAchSlot(slotIndex: number) {
		const currentIds = validShowcaseGames.map((g) => g.game.id);
		const nextAchs: ShowcaseAchievementRef[] = validShowcaseAchievements
			.filter((_, idx) => idx !== slotIndex)
			.map((item) => ({ game_id: item.game.id, ach_key: item.achKey }));
		await persistShowcase({ games: currentIds, achievements: nextAchs });
	}

	async function autoFillShowcase() {
		const sortedPlatinums = [...platinumGameItems].sort(
			(a, b) =>
				b.progress.totalBase - a.progress.totalBase ||
				b.progress.unlockedAll - a.progress.unlockedAll ||
				(b.game.playtime_seconds ?? 0) - (a.game.playtime_seconds ?? 0)
		);

		const bothFull = validShowcaseGames.length >= 3 && validShowcaseAchievements.length >= 3;

		let nextGameIds: string[];
		if (bothFull || validShowcaseGames.length === 0) {
			nextGameIds = sortedPlatinums.slice(0, 3).map((item) => item.game.id);
		} else {
			nextGameIds = validShowcaseGames.map((item) => item.game.id);
			const existingIds = new SvelteSet(nextGameIds);
			for (const item of sortedPlatinums) {
				if (nextGameIds.length >= 3) break;
				if (!existingIds.has(item.game.id)) {
					nextGameIds.push(item.game.id);
					existingIds.add(item.game.id);
				}
			}
		}

		let nextAchs: ShowcaseAchievementRef[];
		if (bothFull || validShowcaseAchievements.length === 0) {
			nextAchs = unlockedAchievementsByRarity.slice(0, 3).map((item) => ({
				game_id: item.game.id,
				ach_key: item.achKey
			}));
		} else {
			nextAchs = validShowcaseAchievements.map((item) => ({
				game_id: item.game.id,
				ach_key: item.achKey
			}));
			for (const item of unlockedAchievementsByRarity) {
				if (nextAchs.length >= 3) break;
				if (!nextAchs.some((ref) => isSameAchRef(ref, item.game.id, item.achKey))) {
					nextAchs.push({ game_id: item.game.id, ach_key: item.achKey });
				}
			}
		}

		await persistShowcase({ games: nextGameIds, achievements: nextAchs });
	}

	// --- 1280x720 Kuro Canvas PNG export ---
	function loadImg(src: string): Promise<HTMLImageElement | null> {
		return new Promise((resolveImg) => {
			if (!src) return resolveImg(null);
			let settled = false;
			const img = new Image();
			const timer = setTimeout(() => {
				if (settled) return;
				settled = true;
				resolveImg(null);
			}, 5000);
			img.crossOrigin = 'anonymous';
			img.onload = () => {
				if (settled) return;
				settled = true;
				clearTimeout(timer);
				resolveImg(img);
			};
			img.onerror = () => {
				if (settled) return;
				settled = true;
				clearTimeout(timer);
				resolveImg(null);
			};
			img.src = src;
		});
	}

	async function loadFirstAvailableImg(urls: readonly string[]): Promise<HTMLImageElement | null> {
		for (const url of urls) {
			const img = await loadImg(url);
			if (img) return img;
		}
		return null;
	}

	function drawRoundedRect(
		ctx: CanvasRenderingContext2D,
		x: number,
		y: number,
		w: number,
		h: number,
		r: number
	) {
		ctx.beginPath();
		ctx.roundRect(x, y, w, h, r);
	}

	function drawImageCover(
		ctx: CanvasRenderingContext2D,
		img: HTMLImageElement,
		x: number,
		y: number,
		w: number,
		h: number
	) {
		const scale = Math.max(w / img.width, h / img.height);
		const dw = img.width * scale;
		const dh = img.height * scale;
		ctx.drawImage(img, x + (w - dw) / 2, y + (h - dh) / 2, dw, dh);
	}

	function truncateCanvasText(
		ctx: CanvasRenderingContext2D,
		text: string,
		maxWidth: number
	): string {
		if (!text) return '';
		if (ctx.measureText(text).width <= maxWidth) return text;
		const ellipsis = '…';
		let low = 0;
		let high = text.length;
		while (low < high) {
			const mid = Math.ceil((low + high) / 2);
			const candidate = text.slice(0, mid).trimEnd() + ellipsis;
			if (ctx.measureText(candidate).width <= maxWidth) {
				low = mid;
			} else {
				high = mid - 1;
			}
		}
		return text.slice(0, low).trimEnd() + ellipsis;
	}

	async function exportGlobalProfileCard() {
		if (isExportingPng) return;
		isExportingPng = true;

		try {
			const W = 1280;
			const H = 720;
			const canvas = document.createElement('canvas');
			canvas.width = W;
			canvas.height = H;
			const ctx = canvas.getContext('2d');
			if (!ctx) return;

			const showcaseGames = validShowcaseGames.slice(0, 3);
			const showcaseAchs = validShowcaseAchievements.slice(0, 3);

			const [avatarImg, gameImgs, achImgs] = await Promise.all([
				$steamUser?.avatarfull ? loadImg($steamUser.avatarfull) : Promise.resolve(null),
				Promise.all(
					showcaseGames.map((item) =>
						loadFirstAvailableImg(getGameCoverCandidates(item.game, $customArtwork[item.game.id]))
					)
				),
				Promise.all(showcaseAchs.map((item) => loadImg(item.ach.icon)))
			]);

			// Read active theme accent for non-gold pills/bars on the dark export canvas
			const rootStyles =
				typeof window !== 'undefined' ? getComputedStyle(document.documentElement) : null;
			const rawAccent = rootStyles?.getPropertyValue('--accent').trim() || '';
			const rawAccentText = rootStyles?.getPropertyValue('--accent-text').trim() || '';
			const isDarkMono =
				rawAccent.toLowerCase() === '#18181b' || rawAccent.toLowerCase() === '#1b1b1b';
			const accentColor = !rawAccent || isDarkMono ? '#ffffff' : rawAccent;
			const accentTextColor =
				!rawAccent || isDarkMono ? '#1b1b1b' : rawAccentText || getContrastTextForBg(accentColor);

			// Kuro monochrome base canvas (#1b1b1b)
			ctx.fillStyle = '#1b1b1b';
			ctx.fillRect(0, 0, W, H);

			// Subtle monochrome top-left highlight & restrained gold platinum aura
			const softLight = ctx.createRadialGradient(200, 90, 10, 200, 90, 560);
			softLight.addColorStop(0, 'rgba(255, 255, 255, 0.035)');
			softLight.addColorStop(1, 'rgba(255, 255, 255, 0)');
			ctx.fillStyle = softLight;
			ctx.fillRect(0, 0, W, H);

			const goldAura = ctx.createRadialGradient(1100, 110, 10, 1100, 110, 420);
			goldAura.addColorStop(0, 'rgba(234, 179, 8, 0.08)');
			goldAura.addColorStop(1, 'rgba(234, 179, 8, 0)');
			ctx.fillStyle = goldAura;
			ctx.fillRect(0, 0, W, H);

			// Outer Kuro Bento surface (#232323, 1px hairline border)
			ctx.save();
			ctx.fillStyle = '#232323';
			ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
			ctx.lineWidth = 1.5;
			drawRoundedRect(ctx, 24, 24, W - 48, H - 48, 24);
			ctx.fill();
			ctx.stroke();
			ctx.restore();

			// Player Header Panel
			const hx = 48;
			const hy = 46;
			const hw = W - 96;
			const hh = 132;
			ctx.save();
			ctx.fillStyle = '#1b1b1b';
			ctx.strokeStyle = 'rgba(255, 255, 255, 0.07)';
			ctx.lineWidth = 1;
			drawRoundedRect(ctx, hx, hy, hw, hh, 18);
			ctx.fill();
			ctx.stroke();
			ctx.restore();

			const username =
				$steamUser?.personaname || $settings.raUsername || $i18n.t('settings.unknownPlayer');
			const avatarCx = hx + 66;
			const avatarCy = hy + hh / 2;
			const avatarR = 40;

			// Avatar circle with crisp monochrome ring
			ctx.save();
			ctx.beginPath();
			ctx.arc(avatarCx, avatarCy, avatarR + 3, 0, Math.PI * 2);
			ctx.strokeStyle = $totalCompletedGames > 0 ? '#eab308' : 'rgba(255, 255, 255, 0.24)';
			ctx.lineWidth = 2;
			ctx.stroke();

			ctx.beginPath();
			ctx.arc(avatarCx, avatarCy, avatarR, 0, Math.PI * 2);
			ctx.clip();
			if (avatarImg) {
				drawImageCover(
					ctx,
					avatarImg,
					avatarCx - avatarR,
					avatarCy - avatarR,
					avatarR * 2,
					avatarR * 2
				);
			} else {
				ctx.fillStyle = '#2a2a2a';
				ctx.fillRect(avatarCx - avatarR, avatarCy - avatarR, avatarR * 2, avatarR * 2);
				ctx.fillStyle = '#ffffff';
				ctx.font = '800 28px Inter, "Segoe UI", system-ui, sans-serif';
				ctx.textAlign = 'center';
				ctx.textBaseline = 'middle';
				ctx.fillText(getInitials(username), avatarCx, avatarCy + 1);
			}
			ctx.restore();

			// Username & accent Level pill
			const infoX = hx + 128;
			ctx.textAlign = 'left';
			ctx.textBaseline = 'alphabetic';
			ctx.font = '800 28px Inter, "Segoe UI", system-ui, sans-serif';
			const displayName = truncateCanvasText(ctx, username, 450);
			ctx.fillStyle = '#ffffff';
			ctx.fillText(displayName, infoX, hy + 46);

			const nameW = ctx.measureText(displayName).width;
			const levelLabel = $i18n.t('stats.showcase.cardLevel', { level: $profileRank.level });
			ctx.font = '700 12px Inter, "Segoe UI", system-ui, sans-serif';
			const lvlTextW = ctx.measureText(levelLabel).width;
			const lvlPillX = infoX + nameW + 14;
			const lvlPillY = hy + 25;
			const lvlPillW = lvlTextW + 22;
			const lvlPillH = 24;

			ctx.save();
			ctx.fillStyle = accentColor;
			drawRoundedRect(ctx, lvlPillX, lvlPillY, lvlPillW, lvlPillH, 12);
			ctx.fill();
			ctx.fillStyle = accentTextColor;
			ctx.textAlign = 'center';
			ctx.textBaseline = 'middle';
			ctx.fillText(levelLabel, lvlPillX + lvlPillW / 2, lvlPillY + lvlPillH / 2 + 0.5);
			ctx.restore();

			// Gamerscore + Unlocked achievements line
			ctx.textAlign = 'left';
			ctx.textBaseline = 'alphabetic';
			const scoreStr = `${$profileRank.score.toLocaleString($i18n.locale)} G`;
			ctx.font = '700 15px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillStyle = '#ffffff';
			ctx.fillText(scoreStr, infoX, hy + 76);
			const scoreW = ctx.measureText(scoreStr).width;

			const unlockedSummary = `  ·  ${$totalUnlockedAchievements.toLocaleString($i18n.locale)} ${$i18n.t('stats.unlockedAchievementsLabel')}`;
			ctx.font = '500 14px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillStyle = '#a1a1aa';
			ctx.fillText(truncateCanvasText(ctx, unlockedSummary, 430), infoX + scoreW, hy + 76);

			// Slim XP progress bar (#121212 track, accent fill)
			const xpBarX = infoX;
			const xpBarY = hy + 96;
			const xpBarW = 340;
			const xpBarH = 6;
			ctx.save();
			ctx.fillStyle = '#121212';
			drawRoundedRect(ctx, xpBarX, xpBarY, xpBarW, xpBarH, 3);
			ctx.fill();

			const fillPct = Math.max(0, Math.min(100, $profileRank.progressPct));
			if (fillPct > 0) {
				const fillW = Math.max(6, (xpBarW * fillPct) / 100);
				ctx.fillStyle = accentColor;
				drawRoundedRect(ctx, xpBarX, xpBarY, fillW, xpBarH, 3);
				ctx.fill();
			}
			ctx.restore();

			ctx.fillStyle = '#71717a';
			ctx.font = '500 12px Inter, "Segoe UI", system-ui, sans-serif';
			const xpCaption = `${$profileRank.currentLevelXp.toLocaleString($i18n.locale)} / ${$profileRank.nextLevelXp.toLocaleString($i18n.locale)} XP (${$profileRank.progressPct}%)`;
			ctx.fillText(xpCaption, xpBarX + xpBarW + 14, xpBarY + 7);

			// Right side: Completion % badge + Total Platinums gold badge
			const platBadgeW = 168;
			const platBadgeH = 92;
			const platBadgeX = hx + hw - platBadgeW - 20;
			const platBadgeY = hy + 20;

			const rateBadgeW = 152;
			const rateBadgeX = platBadgeX - rateBadgeW - 12;
			const rateBadgeY = hy + 20;

			ctx.save();
			ctx.fillStyle = '#232323';
			ctx.strokeStyle = 'rgba(255, 255, 255, 0.07)';
			ctx.lineWidth = 1;
			drawRoundedRect(ctx, rateBadgeX, rateBadgeY, rateBadgeW, platBadgeH, 14);
			ctx.fill();
			ctx.stroke();

			ctx.textAlign = 'center';
			ctx.fillStyle = isGlobalComplete ? '#eab308' : accentColor;
			ctx.font = '800 26px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(`${globalCompletionRate}%`, rateBadgeX + rateBadgeW / 2, rateBadgeY + 48);
			ctx.fillStyle = '#71717a';
			ctx.font = '600 11px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(
				truncateCanvasText(ctx, $i18n.t('stats.completionLabel').toUpperCase(), rateBadgeW - 16),
				rateBadgeX + rateBadgeW / 2,
				rateBadgeY + 72
			);

			// Platinums badge (gold accent)
			ctx.fillStyle = '#232323';
			ctx.strokeStyle = 'rgba(234, 179, 8, 0.36)';
			ctx.lineWidth = 1.25;
			drawRoundedRect(ctx, platBadgeX, platBadgeY, platBadgeW, platBadgeH, 14);
			ctx.fill();
			ctx.stroke();

			ctx.fillStyle = '#eab308';
			ctx.font = '800 30px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(String($totalCompletedGames), platBadgeX + platBadgeW / 2, platBadgeY + 48);
			ctx.fillStyle = '#facc15';
			ctx.font = '600 11px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(
				truncateCanvasText(
					ctx,
					$i18n.t('stats.showcase.cardPlatinums').toUpperCase(),
					platBadgeW - 16
				),
				platBadgeX + platBadgeW / 2,
				platBadgeY + 72
			);
			ctx.restore();

			// Two Showcase Panels
			const panelY = 200;
			const panelH = 448;
			const panelW = 582;
			const leftX = 48;
			const rightX = 650;

			const drawPanelFrame = (px: number, title: string, count: number, accentGold: boolean) => {
				ctx.save();
				ctx.fillStyle = '#1b1b1b';
				ctx.strokeStyle = 'rgba(255, 255, 255, 0.07)';
				ctx.lineWidth = 1;
				drawRoundedRect(ctx, px, panelY, panelW, panelH, 18);
				ctx.fill();
				ctx.stroke();

				ctx.fillStyle = accentGold ? '#eab308' : accentColor;
				ctx.beginPath();
				ctx.arc(px + 24, panelY + 29, 3.5, 0, Math.PI * 2);
				ctx.fill();

				ctx.textAlign = 'left';
				ctx.textBaseline = 'middle';
				ctx.fillStyle = '#ffffff';
				ctx.font = '700 13px Inter, "Segoe UI", system-ui, sans-serif';
				ctx.fillText(truncateCanvasText(ctx, title, panelW - 104), px + 36, panelY + 29);

				ctx.textAlign = 'right';
				ctx.fillStyle = '#71717a';
				ctx.font = '600 12px Inter, "Segoe UI", system-ui, sans-serif';
				ctx.fillText(`${count} / 3`, px + panelW - 22, panelY + 29);

				ctx.strokeStyle = 'rgba(255, 255, 255, 0.07)';
				ctx.beginPath();
				ctx.moveTo(px + 20, panelY + 52);
				ctx.lineTo(px + panelW - 20, panelY + 52);
				ctx.stroke();
				ctx.restore();
			};

			// Left Panel: 3 Vertical 2:3 Platinum Cover Cards
			drawPanelFrame(
				leftX,
				$i18n.t('stats.showcase.platinumGamesTitle'),
				showcaseGames.length,
				true
			);
			const coverGap = 16;
			const coverW = Math.floor((panelW - 40 - coverGap * 2) / 3);
			const coverH = Math.round(coverW * 1.5);
			const coverTop = panelY + 70;

			for (let idx = 0; idx < 3; idx++) {
				const cx = leftX + 20 + idx * (coverW + coverGap);
				const slot = showcaseGames[idx];

				if (slot) {
					const gameImg = gameImgs[idx];

					// Soft ambient golden shadow glow behind the platinum poster
					ctx.save();
					ctx.shadowColor = 'rgba(234, 179, 8, 0.34)';
					ctx.shadowBlur = 18;
					ctx.shadowOffsetX = 0;
					ctx.shadowOffsetY = 2;
					ctx.fillStyle = '#121212';
					drawRoundedRect(ctx, cx, coverTop, coverW, coverH, 12);
					ctx.fill();
					ctx.restore();

					// Clipped cover artwork + subtle top golden highlight sheen
					ctx.save();
					drawRoundedRect(ctx, cx, coverTop, coverW, coverH, 12);
					ctx.clip();
					if (gameImg) {
						drawImageCover(ctx, gameImg, cx, coverTop, coverW, coverH);
					} else {
						ctx.fillStyle = '#2a2a2a';
						ctx.fillRect(cx, coverTop, coverW, coverH);
						ctx.fillStyle = 'rgba(255, 255, 255, 0.24)';
						ctx.font = '800 32px Inter, "Segoe UI", system-ui, sans-serif';
						ctx.textAlign = 'center';
						ctx.textBaseline = 'middle';
						ctx.fillText(getInitials(slot.game.name), cx + coverW / 2, coverTop + coverH / 2);
					}

					const sheen = ctx.createLinearGradient(cx, coverTop, cx, coverTop + coverH * 0.42);
					sheen.addColorStop(0, 'rgba(254, 240, 138, 0.2)');
					sheen.addColorStop(0.45, 'rgba(250, 204, 21, 0.05)');
					sheen.addColorStop(1, 'rgba(250, 204, 21, 0)');
					ctx.fillStyle = sheen;
					ctx.fillRect(cx, coverTop, coverW, coverH * 0.42);
					ctx.restore();

					// Crisp golden frame border
					ctx.save();
					ctx.strokeStyle = 'rgba(250, 204, 21, 0.78)';
					ctx.lineWidth = 1.75;
					drawRoundedRect(ctx, cx, coverTop, coverW, coverH, 12);
					ctx.stroke();
					ctx.restore();

					// Game title + progress underneath
					ctx.textAlign = 'left';
					ctx.textBaseline = 'alphabetic';
					ctx.fillStyle = '#ffffff';
					ctx.font = '600 14px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.fillText(truncateCanvasText(ctx, slot.game.name, coverW), cx, coverTop + coverH + 24);

					ctx.fillStyle = '#eab308';
					ctx.font = '600 12px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.fillText(
						`${slot.progress.unlockedBase} / ${slot.progress.totalBase}`,
						cx,
						coverTop + coverH + 44
					);
				} else {
					ctx.save();
					ctx.fillStyle = '#121212';
					ctx.strokeStyle = 'rgba(255, 255, 255, 0.12)';
					ctx.lineWidth = 1;
					ctx.setLineDash([5, 5]);
					drawRoundedRect(ctx, cx, coverTop, coverW, coverH, 12);
					ctx.fill();
					ctx.stroke();
					ctx.setLineDash([]);
					ctx.fillStyle = '#71717a';
					ctx.font = '500 12px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.textAlign = 'center';
					ctx.textBaseline = 'middle';
					ctx.fillText(
						truncateCanvasText(ctx, $i18n.t('stats.showcase.emptyGameSlot'), coverW - 20),
						cx + coverW / 2,
						coverTop + coverH / 2
					);
					ctx.restore();
				}
			}

			// Right Panel: 3 Rarest Achievements
			drawPanelFrame(
				rightX,
				$i18n.t('stats.showcase.rareAchievementsTitle'),
				showcaseAchs.length,
				false
			);
			for (let idx = 0; idx < 3; idx++) {
				const rowX = rightX + 20;
				const rowY = panelY + 70 + idx * 122;
				const rowW = panelW - 40;
				const rowH = 108;
				const slot = showcaseAchs[idx];

				if (slot) {
					const tier = getRarityTier7(slot.ach.completionpercentage);
					const dotHex = RARITY_HEX[tier];

					ctx.save();
					ctx.fillStyle = '#232323';
					ctx.strokeStyle = 'rgba(255, 255, 255, 0.07)';
					ctx.lineWidth = 1;
					drawRoundedRect(ctx, rowX, rowY, rowW, rowH, 14);
					ctx.fill();
					ctx.stroke();
					ctx.restore();

					const iconX = rowX + 16;
					const iconY = rowY + 17;
					const iconSize = 74;
					const achImg = achImgs[idx];

					ctx.save();
					drawRoundedRect(ctx, iconX, iconY, iconSize, iconSize, 10);
					ctx.clip();
					if (achImg) {
						drawImageCover(ctx, achImg, iconX, iconY, iconSize, iconSize);
					} else {
						ctx.fillStyle = '#2a2a2a';
						ctx.fillRect(iconX, iconY, iconSize, iconSize);
						ctx.fillStyle = '#a1a1aa';
						ctx.font = '700 20px Inter, "Segoe UI", system-ui, sans-serif';
						ctx.textAlign = 'center';
						ctx.textBaseline = 'middle';
						ctx.fillText(
							getInitials(slot.ach.name || slot.ach.key),
							iconX + iconSize / 2,
							iconY + iconSize / 2
						);
					}
					ctx.restore();

					// Monochrome rarity pill with 6px colored dot
					const rarityLabel = formatRarityPct(slot.ach.completionpercentage);
					ctx.save();
					ctx.font = '700 12px Inter, "Segoe UI", system-ui, sans-serif';
					const textW = ctx.measureText(rarityLabel).width;
					const pillW = Math.max(66, textW + 32);
					const pillH = 28;
					const pillX = rowX + rowW - pillW - 16;
					const pillY = rowY + (rowH - pillH) / 2;
					ctx.fillStyle = '#121212';
					ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
					ctx.lineWidth = 1;
					drawRoundedRect(ctx, pillX, pillY, pillW, pillH, 14);
					ctx.fill();
					ctx.stroke();

					ctx.fillStyle = dotHex;
					ctx.beginPath();
					ctx.arc(pillX + 14, pillY + pillH / 2, 3, 0, Math.PI * 2);
					ctx.fill();

					ctx.fillStyle = '#ffffff';
					ctx.textAlign = 'left';
					ctx.textBaseline = 'middle';
					ctx.fillText(rarityLabel, pillX + 23, pillY + pillH / 2 + 0.5);
					ctx.restore();

					const tx = iconX + iconSize + 16;
					const maxTextW = rowX + rowW - tx - pillW - 30;

					ctx.textAlign = 'left';
					ctx.textBaseline = 'alphabetic';
					ctx.fillStyle = '#ffffff';
					ctx.font = '700 16px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.fillText(
						truncateCanvasText(ctx, slot.ach.name || slot.ach.key, maxTextW),
						tx,
						rowY + 38
					);

					ctx.fillStyle = '#a1a1aa';
					ctx.font = '600 13px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.fillText(truncateCanvasText(ctx, slot.game.name, maxTextW), tx, rowY + 60);

					if (slot.ach.desc) {
						ctx.fillStyle = '#71717a';
						ctx.font = '500 12px Inter, "Segoe UI", system-ui, sans-serif';
						ctx.fillText(truncateCanvasText(ctx, slot.ach.desc, maxTextW), tx, rowY + 82);
					}
				} else {
					ctx.save();
					ctx.fillStyle = '#121212';
					ctx.strokeStyle = 'rgba(255, 255, 255, 0.12)';
					ctx.lineWidth = 1;
					ctx.setLineDash([5, 5]);
					drawRoundedRect(ctx, rowX, rowY, rowW, rowH, 14);
					ctx.fill();
					ctx.stroke();
					ctx.setLineDash([]);
					ctx.fillStyle = '#71717a';
					ctx.font = '500 13px Inter, "Segoe UI", system-ui, sans-serif';
					ctx.textAlign = 'center';
					ctx.textBaseline = 'middle';
					ctx.fillText($i18n.t('stats.showcase.emptyAchSlot'), rowX + rowW / 2, rowY + rowH / 2);
					ctx.restore();
				}
			}

			// Footer
			ctx.textAlign = 'left';
			ctx.textBaseline = 'middle';
			ctx.fillStyle = '#ffffff';
			ctx.font = '800 12px Inter, "Segoe UI", system-ui, sans-serif';
			const brandText = 'ACCOLADE';
			ctx.fillText(brandText, 48, H - 46);
			const brandW = ctx.measureText(brandText).width;
			ctx.fillStyle = '#71717a';
			ctx.font = '600 12px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(`  ·  ${$i18n.t('stats.showcase.cardTitle')}`, 48 + brandW, H - 46);

			ctx.textAlign = 'right';
			ctx.fillStyle = '#71717a';
			ctx.font = '500 12px Inter, "Segoe UI", system-ui, sans-serif';
			ctx.fillText(
				new Date().toLocaleDateString($i18n.locale, {
					day: 'numeric',
					month: 'short',
					year: 'numeric'
				}),
				W - 48,
				H - 46
			);

			const blob = await new Promise<Blob | null>((resolveBlob) => {
				try {
					canvas.toBlob((b) => resolveBlob(b), 'image/png');
				} catch (err) {
					console.error('Failed to serialize profile card canvas:', err);
					resolveBlob(null);
				}
			});
			if (!blob) return;

			try {
				if (navigator.clipboard && 'ClipboardItem' in window) {
					await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
				}
			} catch {
				// Clipboard write may fail without focus/permissions; download still proceeds
			}

			const url = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = url;
			a.download = 'accolade-profile-card.png';
			a.click();
			setTimeout(() => URL.revokeObjectURL(url), 1000);

			showShowcaseToast($i18n.t('stats.showcase.exportedToast'));
		} catch (err) {
			console.error('Failed to generate profile showcase PNG:', err);
		} finally {
			isExportingPng = false;
		}
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="overview-tab">
	<!-- Row of 4 Monochrome KPI BentoCards with integrated micro-visualizations -->
	<section class="kpi-grid" aria-label={$i18n.t('progression.tab.overview')}>
		<!-- KPI 1: Global Completion Rate + Monochrome SVG Ring Gauge -->
		<BentoCard padding="md" class="kpi-card">
			<div class="kpi-top-row">
				<div class="kpi-copy">
					<span class="kpi-label">{$i18n.t('progression.completionLabel')}</span>
					<span class="kpi-value tabular-nums" class:is-gold={isGlobalComplete}>
						{globalCompletionRate}%
					</span>
					<span class="kpi-sub tabular-nums">
						{$totalUnlockedAchievements.toLocaleString($i18n.locale)} / {totalPossibleAchievements.toLocaleString(
							$i18n.locale
						)}
					</span>
				</div>
				<svg
					class="ring-gauge"
					width="58"
					height="58"
					viewBox="0 0 58 58"
					role="img"
					aria-label="{globalCompletionRate}%"
				>
					<circle class="ring-track" cx="29" cy="29" r="23" />
					<circle
						class="ring-progress"
						class:is-gold={isGlobalComplete}
						cx="29"
						cy="29"
						r="23"
						pathLength="100"
						stroke-dasharray="{Math.min(100, Math.max(0, globalCompletionRate))} 100"
						transform="rotate(-90 29 29)"
					/>
				</svg>
			</div>
		</BentoCard>

		<!-- KPI 2: Platinums & Games + Mini Segmented Completion Bar -->
		<BentoCard padding="md" class="kpi-card">
			<div class="kpi-stack">
				<div class="kpi-header-line">
					<span class="kpi-label">{$i18n.t('main.platinums')}</span>
					<span class="kpi-pill-muted tabular-nums">{formatPlaytime($totalPlaytimeSeconds)}</span>
				</div>
				<div class="kpi-value-line tabular-nums">
					<span class="kpi-value is-gold">{$totalCompletedGames}</span>
					<span class="kpi-denom">/ {$games.length}</span>
				</div>
				<div class="segmented-bar" aria-hidden="true">
					{#if gameBreakdownCounts.completed > 0}
						<span class="seg-completed" style:width="{gameBreakdownCounts.completedPct}%"></span>
					{/if}
					{#if gameBreakdownCounts.inProgress > 0}
						<span class="seg-progress" style:width="{gameBreakdownCounts.inProgressPct}%"></span>
					{/if}
					{#if gameBreakdownCounts.unstarted > 0}
						<span class="seg-unstarted" style:width="{gameBreakdownCounts.unstartedPct}%"></span>
					{/if}
				</div>
				<div class="seg-legend tabular-nums">
					<span class="seg-legend-item">
						<span class="seg-dot is-gold" aria-hidden="true"></span>
						{gameBreakdownCounts.completed}
					</span>
					<span class="seg-legend-item">
						<span class="seg-dot is-white" aria-hidden="true"></span>
						{gameBreakdownCounts.inProgress}
					</span>
					<span class="seg-legend-item">
						<span class="seg-dot is-muted" aria-hidden="true"></span>
						{gameBreakdownCounts.unstarted}
					</span>
				</div>
			</div>
		</BentoCard>

		<!-- KPI 3: Recent 7-day Pace + Delta vs Previous 7d + Mini-Bar Sparkline -->
		<BentoCard padding="md" class="kpi-card">
			<div class="kpi-top-row kpi-pace-layout">
				<div class="kpi-copy">
					<span class="kpi-label">{$i18n.t('progression.recentPace')}</span>
					<div class="kpi-pace-values tabular-nums">
						<span class="kpi-value">{paceStats.last7Total}</span>
						<span
							class="pace-delta"
							class:is-up={paceStats.delta > 0}
							class:is-down={paceStats.delta < 0}
						>
							{paceStats.delta > 0 ? `+${paceStats.delta}` : paceStats.delta}
						</span>
					</div>
					<span class="kpi-sub">
						{$i18n.t('progression.vsPrevWeek')}
					</span>
				</div>
				<svg
					class="sparkline-bars"
					width="92"
					height="44"
					viewBox="0 0 92 44"
					role="img"
					aria-label={$i18n.t('progression.last7Days')}
				>
					{#each paceStats.buckets as bucket, i (bucket.date.getTime())}
						{@const ratio = bucket.count > 0 ? bucket.count / paceStats.maxBucket : 0}
						{@const barH = bucket.count > 0 ? Math.max(6, Math.round(ratio * 38)) : 4}
						{@const x = i * 13 + 1}
						{@const y = 42 - barH}
						<rect
							{x}
							{y}
							width="9"
							height={barH}
							rx="2.5"
							class="spark-bar"
							class:is-active={bucket.count > 0}
							class:is-today={i === 6 && bucket.count > 0}
						>
							<title>{bucket.label}: {bucket.count}</title>
						</rect>
					{/each}
				</svg>
			</div>
		</BentoCard>

		<!-- KPI 4: Level & Gamerscore + Slim White XP Progress Bar -->
		<BentoCard padding="md" class="kpi-card">
			<div class="kpi-stack">
				<div class="kpi-header-line">
					<span class="kpi-label">{$i18n.t('main.gamerscore')}</span>
					<span class="lvl-badge tabular-nums">LVL {$profileRank.level}</span>
				</div>
				<span class="kpi-value tabular-nums">
					{$profileRank.score.toLocaleString($i18n.locale)} G
				</span>
				<div class="xp-track" aria-hidden="true">
					<div class="xp-fill" style:width="{$profileRank.progressPct}%"></div>
				</div>
				<div class="xp-caption tabular-nums">
					<span>
						{$profileRank.currentLevelXp.toLocaleString($i18n.locale)} / {$profileRank.nextLevelXp.toLocaleString(
							$i18n.locale
						)} XP
					</span>
					<span>{$profileRank.progressPct}%</span>
				</div>
			</div>
		</BentoCard>
	</section>

	<!-- Vitrine de Profil BentoCard -->
	<BentoCard
		title={$i18n.t('progression.showcaseTitle')}
		subtitle={$i18n.t('stats.showcase.subtitle')}
		padding="lg"
	>
		{#snippet headerRight()}
			<div class="showcase-actions">
				{#if showcaseToast}
					<span class="showcase-toast" role="status">
						<span class="toast-dot" aria-hidden="true"></span>
						{showcaseToast}
					</span>
				{/if}
				<button
					type="button"
					class="btn-pill-subtle"
					disabled={showcaseSaving ||
						(platinumGameItems.length === 0 && unlockedAchievementsByRarity.length === 0)}
					onclick={() => void autoFillShowcase()}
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
						<path
							d="m12 3-1.912 5.813a2 2 0 0 1-1.275 1.275L3 12l5.813 1.912a2 2 0 0 1 1.275 1.275L12 21l1.912-5.813a2 2 0 0 1 1.275-1.275L21 12l-5.813-1.912a2 2 0 0 1-1.275-1.275L12 3Z"
						/>
					</svg>
					<span>{$i18n.t('progression.autoFill')}</span>
				</button>
				<button
					type="button"
					class="btn-pill-primary"
					disabled={isExportingPng}
					onclick={() => void exportGlobalProfileCard()}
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
						<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
						<polyline points="7 10 12 15 17 10" />
						<line x1="12" x2="12" y1="15" y2="3" />
					</svg>
					<span>
						{isExportingPng
							? $i18n.t('stats.showcase.exportingPng')
							: $i18n.t('progression.exportPng')}
					</span>
				</button>
			</div>
		{/snippet}

		<div class="showcase-grid">
			<!-- Left: 3 coups de cœur 100 % as vertical 2:3 cover cards -->
			<div class="showcase-column">
				<div class="showcase-col-head">
					<h3>{$i18n.t('stats.showcase.platinumGamesTitle')}</h3>
					<span class="showcase-counter tabular-nums">{validShowcaseGames.length}/3</span>
				</div>

				<div class="cover-slots-grid">
					{#each SHOWCASE_SLOTS as slotIdx (slotIdx)}
						{@const slotGame = validShowcaseGames[slotIdx] ?? null}
						{#if slotGame}
							{@const coverUrl = getBestCoverImage(slotGame.game)}
							<div class="cover-slot-wrap">
								<button
									type="button"
									class="cover-slot-card"
									onclick={() => openGamePicker(slotIdx)}
									title={slotGame.game.name}
								>
									<div class="cover-poster">
										{#if coverUrl}
											<img
												src={coverUrl}
												alt={slotGame.game.name}
												loading="lazy"
												decoding="async"
												onerror={() => failedImages.add(coverUrl)}
											/>
										{:else}
											<div class="cover-poster-fallback" aria-hidden="true">
												<span class="poster-monogram">{getInitials(slotGame.game.name)}</span>
												<span class="poster-fallback-title">{slotGame.game.name}</span>
											</div>
										{/if}
									</div>
									<div class="cover-slot-meta">
										<span class="cover-slot-title">{slotGame.game.name}</span>
										<span class="cover-slot-sub tabular-nums">
											<svg
												class="cover-trophy-icon"
												width="11"
												height="11"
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
											<span>{slotGame.progress.unlockedBase}/{slotGame.progress.totalBase}</span>
										</span>
									</div>
								</button>
								<button
									type="button"
									class="slot-remove-float"
									title={$i18n.t('stats.showcase.removeSlot')}
									aria-label={$i18n.t('stats.showcase.removeSlot')}
									disabled={showcaseSaving}
									onclick={() => void removeGameSlot(slotIdx)}
								>
									<svg
										width="12"
										height="12"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2.4"
										stroke-linecap="round"
										aria-hidden="true"
									>
										<line x1="18" y1="6" x2="6" y2="18" />
										<line x1="6" y1="6" x2="18" y2="18" />
									</svg>
								</button>
							</div>
						{:else}
							<button
								type="button"
								class="cover-slot-empty"
								onclick={() => openGamePicker(slotIdx)}
							>
								<span class="empty-plus" aria-hidden="true">+</span>
								<span class="empty-hint">{$i18n.t('stats.showcase.emptyGameSlot')}</span>
							</button>
						{/if}
					{/each}
				</div>
			</div>

			<!-- Right: 3 rarest unlocked achievements -->
			<div class="showcase-column">
				<div class="showcase-col-head">
					<h3>{$i18n.t('stats.showcase.rareAchievementsTitle')}</h3>
					<span class="showcase-counter tabular-nums">{validShowcaseAchievements.length}/3</span>
				</div>

				<div class="ach-slots-stack">
					{#each SHOWCASE_SLOTS as slotIdx (slotIdx)}
						{@const slotAch = validShowcaseAchievements[slotIdx] ?? null}
						{#if slotAch}
							{@const rarityTier = getRarityTier7(slotAch.ach.completionpercentage)}
							{@const rarityVar = getRarityCssVar(rarityTier)}
							{@const achIcon =
								slotAch.ach.icon && !failedImages.has(slotAch.ach.icon) ? slotAch.ach.icon : null}
							<div class="ach-slot-wrap">
								<button type="button" class="ach-slot-card" onclick={() => openAchPicker(slotIdx)}>
									{#if achIcon}
										<img
											class="ach-slot-icon has-rarity-glow"
											data-rarity={rarityTier}
											style:--rarity-color={rarityVar}
											src={achIcon}
											alt={slotAch.ach.name || slotAch.ach.key}
											loading="lazy"
											decoding="async"
											onerror={() => failedImages.add(achIcon)}
										/>
									{:else}
										<div
											class="ach-slot-fallback has-rarity-glow"
											data-rarity={rarityTier}
											style:--rarity-color={rarityVar}
											aria-hidden="true"
										>
											{getInitials(slotAch.ach.name || slotAch.ach.key)}
										</div>
									{/if}
									<div class="ach-slot-info">
										<span class="ach-slot-name">{slotAch.ach.name || slotAch.ach.key}</span>
										<span class="ach-slot-game">{slotAch.game.name}</span>
										{#if slotAch.ach.desc}
											<span class="ach-slot-desc">{slotAch.ach.desc}</span>
										{/if}
									</div>
									<span class="ach-rarity-readout tabular-nums">
										<span class="rarity-dot" style:background={rarityVar} aria-hidden="true"></span>
										<span>{formatRarityPct(slotAch.ach.completionpercentage)}</span>
									</span>
								</button>
								<button
									type="button"
									class="slot-remove-inline"
									title={$i18n.t('stats.showcase.removeSlot')}
									aria-label={$i18n.t('stats.showcase.removeSlot')}
									disabled={showcaseSaving}
									onclick={() => void removeAchSlot(slotIdx)}
								>
									<svg
										width="12"
										height="12"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2.4"
										stroke-linecap="round"
										aria-hidden="true"
									>
										<line x1="18" y1="6" x2="6" y2="18" />
										<line x1="6" y1="6" x2="18" y2="18" />
									</svg>
								</button>
							</div>
						{:else}
							<button type="button" class="ach-slot-empty" onclick={() => openAchPicker(slotIdx)}>
								<span class="empty-plus" aria-hidden="true">+</span>
								<span class="empty-hint">{$i18n.t('stats.showcase.emptyAchSlot')}</span>
							</button>
						{/if}
					{/each}
				</div>
			</div>
		</div>
	</BentoCard>
</div>

<!-- Search Picker Modal (Escape closes) -->
{#if pickerState}
	<div class="picker-overlay">
		<button
			type="button"
			class="picker-backdrop"
			aria-label={$i18n.t('button.close')}
			tabindex="-1"
			onclick={closePicker}
		></button>
		<div
			class="picker-modal"
			role="dialog"
			aria-modal="true"
			aria-labelledby="showcase-picker-title"
			tabindex="-1"
			bind:this={pickerModalEl}
		>
			<div class="picker-header">
				<h2 id="showcase-picker-title">
					{pickerState.kind === 'game'
						? $i18n.t('stats.showcase.selectGameModalTitle')
						: $i18n.t('stats.showcase.selectAchModalTitle')}
				</h2>
				<button
					type="button"
					class="picker-close"
					aria-label={$i18n.t('button.close')}
					onclick={closePicker}
				>
					<svg
						width="15"
						height="15"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						aria-hidden="true"
					>
						<line x1="18" y1="6" x2="6" y2="18" />
						<line x1="6" y1="6" x2="18" y2="18" />
					</svg>
				</button>
			</div>

			{#if pickerState.kind === 'game'}
				{#if platinumGameItems.length === 0}
					<div class="picker-empty">
						<p>{$i18n.t('stats.showcase.noPlatinumYet')}</p>
					</div>
				{:else}
					<div class="picker-search">
						<svg
							width="14"
							height="14"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2"
							aria-hidden="true"
						>
							<circle cx="11" cy="11" r="8" />
							<path d="m21 21-4.3-4.3" />
						</svg>
						<input
							type="search"
							bind:this={pickerSearchInputEl}
							bind:value={pickerSearch}
							aria-label={$i18n.t('stats.showcase.searchPlaceholder')}
							placeholder={$i18n.t('stats.showcase.searchPlaceholder')}
						/>
					</div>

					<div class="picker-list">
						{#if filteredPickerGames.length === 0}
							<div class="picker-empty">
								<p>{$i18n.t('games.results', { count: 0 })}</p>
							</div>
						{:else}
							{#each filteredPickerGames as item (item.game.id)}
								{@const isCurrent =
									validShowcaseGames[pickerState.slotIndex]?.game.id === item.game.id}
								{@const isUsedElsewhere = validShowcaseGames.some(
									(g, idx) => idx !== pickerState?.slotIndex && g.game.id === item.game.id
								)}
								{@const thumbUrl = getBestGameThumb(item.game)}
								<button
									type="button"
									class="picker-row"
									class:is-current={isCurrent}
									disabled={isUsedElsewhere || showcaseSaving}
									onclick={() => void selectGameForSlot(item.game.id)}
								>
									{#if thumbUrl}
										<img
											class="picker-thumb"
											src={thumbUrl}
											alt={item.game.name}
											loading="lazy"
											decoding="async"
											onerror={() => failedImages.add(thumbUrl)}
										/>
									{:else}
										<div class="picker-fallback" aria-hidden="true">
											{getInitials(item.game.name)}
										</div>
									{/if}
									<div class="picker-row-info">
										<span class="picker-row-title">{item.game.name}</span>
										<span class="picker-row-sub tabular-nums">
											{item.progress.unlockedBase}/{item.progress.totalBase}
										</span>
									</div>
									<span class="picker-gold-tag tabular-nums">100%</span>
								</button>
							{/each}
						{/if}
					</div>
				{/if}
			{:else if unlockedAchievementsByRarity.length === 0}
				<div class="picker-empty">
					<p>{$i18n.t('stats.showcase.noUnlockedAchYet')}</p>
				</div>
			{:else}
				<div class="picker-search">
					<svg
						width="14"
						height="14"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						aria-hidden="true"
					>
						<circle cx="11" cy="11" r="8" />
						<path d="m21 21-4.3-4.3" />
					</svg>
					<input
						type="search"
						bind:this={pickerSearchInputEl}
						bind:value={pickerSearch}
						aria-label={$i18n.t('stats.showcase.searchPlaceholder')}
						placeholder={$i18n.t('stats.showcase.searchPlaceholder')}
					/>
				</div>

				<div class="picker-list">
					{#if filteredPickerAchievements.length === 0}
						<div class="picker-empty">
							<p>{$i18n.t('games.results', { count: 0 })}</p>
						</div>
					{:else}
						{#each filteredPickerAchievements as item (item.game.id + ':' + item.achKey.toLowerCase())}
							{@const currentEntry = validShowcaseAchievements[pickerState.slotIndex]}
							{@const isCurrent = Boolean(
								currentEntry &&
								currentEntry.game.id === item.game.id &&
								currentEntry.achKey.toLowerCase() === item.achKey.toLowerCase()
							)}
							{@const isUsedElsewhere = validShowcaseAchievements.some(
								(entry, idx) =>
									idx !== pickerState?.slotIndex &&
									entry.game.id === item.game.id &&
									entry.achKey.toLowerCase() === item.achKey.toLowerCase()
							)}
							{@const rarityTier = getRarityTier7(item.ach.completionpercentage)}
							{@const rarityVar = getRarityCssVar(rarityTier)}
							{@const achIcon =
								item.ach.icon && !failedImages.has(item.ach.icon) ? item.ach.icon : null}
							<button
								type="button"
								class="picker-row"
								class:is-current={isCurrent}
								disabled={isUsedElsewhere || showcaseSaving}
								onclick={() => void selectAchForSlot(item)}
							>
								{#if achIcon}
									<img
										class="picker-thumb has-rarity-glow"
										data-rarity={rarityTier}
										style:--rarity-color={rarityVar}
										src={achIcon}
										alt={item.ach.name || item.ach.key}
										loading="lazy"
										decoding="async"
										onerror={() => failedImages.add(achIcon)}
									/>
								{:else}
									<div
										class="picker-fallback has-rarity-glow"
										data-rarity={rarityTier}
										style:--rarity-color={rarityVar}
										aria-hidden="true"
									>
										{getInitials(item.ach.name || item.ach.key)}
									</div>
								{/if}
								<div class="picker-row-info">
									<span class="picker-row-title">{item.ach.name || item.ach.key}</span>
									<span class="picker-row-sub">{item.game.name}</span>
								</div>
								<span class="ach-rarity-readout tabular-nums">
									<span class="rarity-dot" style:background={rarityVar} aria-hidden="true"></span>
									<span>{formatRarityPct(item.ach.completionpercentage)}</span>
								</span>
							</button>
						{/each}
					{/if}
				</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	.overview-tab {
		display: flex;
		flex-direction: column;
		gap: 20px;
		min-width: 0;
	}

	/* --- 4 KPI BentoCards --- */
	.kpi-grid {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 14px;
		min-width: 0;
	}

	.kpi-grid :global(.kpi-card) {
		transition:
			transform 0.2s var(--ease-out),
			border-color 0.2s var(--ease-out),
			box-shadow 0.2s var(--ease-out);
	}

	.kpi-grid :global(.kpi-card:hover) {
		transform: translateY(-2px);
		border-color: var(--border-hover);
		box-shadow: 0 10px 24px rgba(0, 0, 0, 0.22);
	}

	:global([data-theme='light']) .kpi-grid :global(.kpi-card:hover) {
		box-shadow: 0 10px 24px rgba(0, 0, 0, 0.08);
	}

	.kpi-top-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		min-width: 0;
		height: 100%;
	}

	.kpi-pace-layout {
		align-items: flex-end;
	}

	.kpi-copy {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.kpi-stack {
		display: flex;
		flex-direction: column;
		gap: 8px;
		min-width: 0;
		height: 100%;
		justify-content: space-between;
	}

	.kpi-header-line {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.kpi-label {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-muted);
		letter-spacing: 0.01em;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.kpi-value {
		font-size: 26px;
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--text-primary);
	}

	.kpi-value.is-gold {
		color: var(--gold);
	}

	.kpi-value-line {
		display: flex;
		align-items: baseline;
		gap: 4px;
	}

	.kpi-denom {
		font-size: 14px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.kpi-sub {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.kpi-pill-muted {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
		padding: 2px 7px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
	}

	/* SVG Ring Gauge */
	.ring-gauge {
		flex-shrink: 0;
	}

	.ring-track {
		fill: none;
		stroke: var(--bg-floating-solid);
		stroke-width: 5;
	}

	.ring-progress {
		fill: none;
		stroke: var(--accent);
		stroke-width: 5;
		stroke-linecap: round;
		transition: stroke-dasharray 0.35s var(--ease-out);
	}

	.ring-progress.is-gold {
		stroke: var(--gold);
	}

	/* Mini Segmented Bar */
	.segmented-bar {
		display: flex;
		gap: 2px;
		width: 100%;
		height: 5px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.seg-completed {
		background: var(--gold);
		height: 100%;
		border-radius: var(--radius-pill);
	}

	.seg-progress {
		background: var(--accent);
		height: 100%;
		border-radius: var(--radius-pill);
	}

	.seg-unstarted {
		background: var(--heat-1);
		height: 100%;
		border-radius: var(--radius-pill);
	}

	.seg-legend {
		display: flex;
		align-items: center;
		gap: 12px;
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.seg-legend-item {
		display: inline-flex;
		align-items: center;
		gap: 5px;
	}

	.seg-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
	}

	.seg-dot.is-gold {
		background: var(--gold);
	}

	.seg-dot.is-white {
		background: var(--accent);
	}

	.seg-dot.is-muted {
		background: var(--heat-1);
	}

	/* 7d Pace & Sparkline */
	.kpi-pace-values {
		display: flex;
		align-items: baseline;
		gap: 8px;
	}

	.pace-delta {
		font-size: 12px;
		font-weight: 700;
		color: var(--text-muted);
	}

	.pace-delta.is-up {
		color: var(--status-ok);
	}

	.pace-delta.is-down {
		color: var(--status-err);
	}

	.sparkline-bars {
		flex-shrink: 0;
		overflow: visible;
	}

	.spark-bar {
		fill: var(--bg-floating-solid);
		transition: fill 0.16s var(--ease-out);
	}

	.spark-bar.is-active {
		fill: color-mix(in srgb, var(--accent) 52%, transparent);
	}

	.spark-bar.is-today {
		fill: var(--accent);
	}

	/* Level & XP Bar */
	.lvl-badge {
		font-size: 10.5px;
		font-weight: 700;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
		color: var(--active-text);
		letter-spacing: 0.02em;
	}

	.xp-track {
		width: 100%;
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.xp-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width 0.35s var(--ease-out);
	}

	.xp-caption {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		font-size: 11px;
		font-weight: 500;
		color: var(--text-muted);
	}

	/* --- Vitrine de Profil --- */
	.showcase-actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
	}

	.showcase-toast {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		font-size: 12px;
		font-weight: 500;
		color: var(--text-primary);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-pill);
		padding: 5px 12px;
		animation: toastIn 200ms var(--ease-spring);
	}

	.toast-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--status-ok);
		flex-shrink: 0;
	}

	.btn-pill-subtle {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 32px;
		padding: 0 13px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.btn-pill-subtle:hover:not(:disabled) {
		color: var(--text-primary);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.btn-pill-subtle:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}

	.btn-pill-primary {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		height: 32px;
		padding: 0 15px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 12.5px;
		font-weight: 700;
		cursor: pointer;
		transition:
			opacity 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.btn-pill-primary:hover:not(:disabled) {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.btn-pill-primary:disabled {
		opacity: 0.55;
		cursor: wait;
	}

	.showcase-grid {
		display: grid;
		grid-template-columns: minmax(0, 1.08fr) minmax(0, 1fr);
		gap: 28px;
		min-width: 0;
	}

	.showcase-column {
		display: flex;
		flex-direction: column;
		gap: 14px;
		min-width: 0;
	}

	.showcase-col-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.showcase-col-head h3 {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--text-secondary);
		margin: 0;
	}

	.showcase-counter {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-muted);
	}

	/* Left: 3 Vertical 2:3 Platinum Cover Cards with Golden Frame & Glow */
	.cover-slots-grid {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 14px;
		min-width: 0;
	}

	.cover-slot-wrap {
		position: relative;
		min-width: 0;
	}

	.cover-slot-card {
		display: flex;
		flex-direction: column;
		gap: 8px;
		width: 100%;
		padding: 0;
		border: none;
		background: transparent;
		text-align: left;
		cursor: pointer;
		min-width: 0;
	}

	.cover-poster {
		position: relative;
		width: 100%;
		aspect-ratio: 2 / 3;
		border-radius: var(--radius-md);
		overflow: hidden;
		background: var(--bg-floating-solid);
		border: 1.5px solid rgba(250, 204, 21, 0.72);
		box-shadow:
			0 0 0 1px rgba(234, 179, 8, 0.25),
			0 0 18px rgba(234, 179, 8, 0.24),
			0 10px 26px rgba(0, 0, 0, 0.45);
		transition:
			transform 0.22s var(--ease-out),
			border-color 0.22s var(--ease-out),
			box-shadow 0.22s var(--ease-out);
	}

	.cover-poster::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: inherit;
		pointer-events: none;
		background: linear-gradient(
			180deg,
			rgba(254, 240, 138, 0.2) 0%,
			rgba(250, 204, 21, 0.05) 18%,
			transparent 42%
		);
		box-shadow: inset 0 1px 0 rgba(254, 249, 195, 0.42);
	}

	.cover-slot-card:hover .cover-poster {
		transform: translateY(-4px) scale(1.015);
		border-color: rgba(253, 224, 71, 0.9);
		box-shadow:
			0 0 0 1px rgba(250, 204, 21, 0.35),
			0 0 26px rgba(250, 204, 21, 0.34),
			0 14px 30px rgba(0, 0, 0, 0.5);
	}

	:global([data-theme='light']) .cover-poster {
		border-color: rgba(202, 138, 4, 0.72);
		box-shadow:
			0 0 0 1px rgba(161, 98, 7, 0.22),
			0 0 16px rgba(202, 138, 4, 0.2),
			0 10px 22px rgba(0, 0, 0, 0.14);
	}

	:global([data-theme='light']) .cover-poster::after {
		background: linear-gradient(
			180deg,
			rgba(255, 255, 255, 0.24) 0%,
			rgba(250, 204, 21, 0.06) 18%,
			transparent 42%
		);
		box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.55);
	}

	:global([data-theme='light']) .cover-slot-card:hover .cover-poster {
		border-color: rgba(161, 98, 7, 0.88);
		box-shadow:
			0 0 0 1px rgba(202, 138, 4, 0.32),
			0 0 22px rgba(202, 138, 4, 0.28),
			0 14px 28px rgba(0, 0, 0, 0.18);
	}

	.cover-poster img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
		transition: transform 0.26s var(--ease-out);
	}

	.cover-slot-card:hover .cover-poster img {
		transform: scale(1.03);
	}

	.cover-poster-fallback {
		width: 100%;
		height: 100%;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		padding: 12px;
		background: linear-gradient(
			160deg,
			var(--bg-surface-elevated) 0%,
			var(--bg-floating-solid) 100%
		);
		text-align: center;
	}

	.poster-monogram {
		font-size: 26px;
		font-weight: 800;
		letter-spacing: -0.04em;
		color: color-mix(in srgb, var(--text-primary) 24%, transparent);
	}

	.poster-fallback-title {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-secondary);
		display: -webkit-box;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		-webkit-box-orient: vertical;
		overflow: hidden;
		line-height: 1.3;
	}

	.cover-slot-meta {
		display: flex;
		flex-direction: column;
		gap: 3px;
		min-width: 0;
		padding: 0 2px;
	}

	.cover-slot-title {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.cover-slot-sub {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: 11px;
		font-weight: 600;
		color: var(--gold);
	}

	.cover-trophy-icon {
		flex-shrink: 0;
	}

	.slot-remove-float {
		position: absolute;
		top: 8px;
		right: 8px;
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: 1px solid rgba(255, 255, 255, 0.14);
		background: rgba(18, 18, 18, 0.86);
		color: #ffffff;
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		opacity: 0;
		pointer-events: none;
		transition:
			opacity 0.16s var(--ease-out),
			background 0.16s var(--ease-out);
	}

	.cover-slot-wrap:hover .slot-remove-float,
	.cover-slot-wrap:focus-within .slot-remove-float {
		opacity: 1;
		pointer-events: auto;
	}

	.slot-remove-float:hover {
		background: var(--status-err);
		border-color: var(--status-err);
	}

	.cover-slot-empty {
		aspect-ratio: 2 / 3;
		width: 100%;
		border-radius: var(--radius-md);
		border: 1px dashed var(--border-hover);
		background: var(--bg-floating-solid);
		color: var(--text-muted);
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		padding: 14px;
		text-align: center;
		cursor: pointer;
		transition:
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.cover-slot-empty:hover {
		border-color: var(--accent-border);
		color: var(--text-primary);
		background: var(--bg-base);
		transform: translateY(-2px);
	}

	/* Right: 3 Rarest Achievements */
	.ach-slots-stack {
		display: flex;
		flex-direction: column;
		gap: 10px;
		flex: 1;
		min-width: 0;
	}

	.ach-slot-wrap {
		position: relative;
		display: flex;
		align-items: stretch;
		min-width: 0;
		flex: 1;
	}

	.ach-slot-card {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 12px 14px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		text-align: left;
		cursor: pointer;
		min-width: 0;
		transition:
			border-color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.ach-slot-card:hover {
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
		transform: translateY(-2px);
	}

	.ach-slot-icon,
	.ach-slot-fallback {
		width: 48px;
		height: 48px;
		border-radius: 10px;
		flex-shrink: 0;
		transition:
			transform 0.2s var(--ease-out),
			border-color 0.2s var(--ease-out),
			box-shadow 0.2s var(--ease-out);
	}

	.ach-slot-icon {
		object-fit: cover;
		display: block;
		background: var(--bg-floating-solid);
	}

	.ach-slot-fallback {
		display: flex;
		align-items: center;
		justify-content: center;
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		font-size: 14px;
		font-weight: 700;
	}

	/* Light, visible rarity glow on showcased rarest achievement icons */
	.ach-slot-icon.has-rarity-glow,
	.ach-slot-fallback.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 48%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 34%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.ach-slot-icon.has-rarity-glow[data-rarity='common'],
	.ach-slot-fallback.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 26%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.ach-slot-icon.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		),
	.ach-slot-fallback.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 62%, transparent);
		box-shadow:
			0 0 15px color-mix(in srgb, var(--rarity-color) 42%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 28%, transparent);
	}

	.ach-slot-card:hover .ach-slot-icon.has-rarity-glow,
	.ach-slot-card:hover .ach-slot-fallback.has-rarity-glow {
		transform: scale(1.045);
		border-color: color-mix(in srgb, var(--rarity-color) 68%, transparent);
		box-shadow:
			0 0 16px color-mix(in srgb, var(--rarity-color) 46%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 32%, transparent);
	}

	.ach-slot-card:hover .ach-slot-icon.has-rarity-glow[data-rarity='common'],
	.ach-slot-card:hover .ach-slot-fallback.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 38%, transparent);
		box-shadow: 0 0 12px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.ach-slot-card:hover
		.ach-slot-icon.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		),
	.ach-slot-card:hover
		.ach-slot-fallback.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 76%, transparent);
		box-shadow:
			0 0 20px color-mix(in srgb, var(--rarity-color) 54%, transparent),
			0 0 8px color-mix(in srgb, var(--rarity-color) 36%, transparent);
	}

	.ach-slot-info {
		display: flex;
		flex-direction: column;
		gap: 2px;
		flex: 1;
		min-width: 0;
	}

	.ach-slot-name {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.ach-slot-game {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.ach-slot-desc {
		font-size: 11.5px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.ach-rarity-readout {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
		padding: 4px 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		flex-shrink: 0;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.slot-remove-inline {
		position: absolute;
		top: 8px;
		right: 8px;
		width: 22px;
		height: 22px;
		border-radius: 50%;
		border: 1px solid var(--border-hover);
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		opacity: 0;
		pointer-events: none;
		transition:
			opacity 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.ach-slot-wrap:hover .slot-remove-inline,
	.ach-slot-wrap:focus-within .slot-remove-inline {
		opacity: 1;
		pointer-events: auto;
	}

	.slot-remove-inline:hover {
		background: var(--status-err);
		border-color: var(--status-err);
		color: #ffffff;
	}

	.ach-slot-empty {
		width: 100%;
		flex: 1;
		min-height: 76px;
		border-radius: var(--radius-md);
		border: 1px dashed var(--border-hover);
		background: var(--bg-floating-solid);
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 14px;
		cursor: pointer;
		transition:
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.ach-slot-empty:hover {
		border-color: var(--accent-border);
		color: var(--text-primary);
		background: var(--bg-base);
		transform: translateY(-2px);
	}

	.empty-plus {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: 1px solid var(--border-hover);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 15px;
		font-weight: 500;
		line-height: 1;
		flex-shrink: 0;
	}

	.empty-hint {
		font-size: 12px;
		font-weight: 500;
	}

	/* --- Search Picker Modal --- */
	.picker-overlay {
		position: fixed;
		inset: 0;
		z-index: 900;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		background: rgba(0, 0, 0, 0.72);
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
		animation: pickerFadeIn 180ms var(--ease-out);
	}

	.picker-backdrop {
		position: absolute;
		inset: 0;
		border: none;
		padding: 0;
		margin: 0;
		background: transparent;
		cursor: default;
	}

	.picker-modal {
		position: relative;
		z-index: 1;
		width: min(540px, 100%);
		max-height: min(76vh, 620px);
		background: var(--bg-surface);
		border: 1px solid var(--border-hover);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-modal);
		display: flex;
		flex-direction: column;
		overflow: hidden;
		animation: pickerScaleIn 240ms var(--ease-spring);
	}

	.picker-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 18px 20px 14px;
		border-bottom: 1px solid var(--border-subtle);
	}

	.picker-header h2 {
		font-size: 15px;
		font-weight: 700;
		color: var(--text-primary);
		margin: 0;
	}

	.picker-close {
		width: 30px;
		height: 30px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			color 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out);
	}

	.picker-close:hover {
		color: var(--text-primary);
		border-color: var(--border-hover);
	}

	.picker-search {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 14px 18px 10px;
		padding: 0 13px;
		height: 38px;
		border-radius: var(--radius-md);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		transition:
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.picker-search:focus-within {
		border-color: var(--accent-border);
		color: var(--text-primary);
	}

	.picker-search input {
		flex: 1;
		min-width: 0;
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: 13px;
		outline: none;
	}

	.picker-search input::placeholder {
		color: var(--text-muted);
	}

	.picker-list {
		flex: 1;
		overflow-y: auto;
		padding: 6px 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.picker-row {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 9px 11px;
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		text-align: left;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			transform 0.14s var(--ease-out);
	}

	.picker-row:hover:not(:disabled) {
		background: var(--bg-surface-elevated);
		border-color: var(--border-subtle);
		transform: translateX(2px);
	}

	.picker-row.is-current {
		background: var(--bg-surface-elevated);
		border-color: var(--accent-border);
	}

	.picker-row:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}

	.picker-thumb,
	.picker-fallback {
		width: 38px;
		height: 38px;
		border-radius: 8px;
		flex-shrink: 0;
		transition:
			transform 0.18s var(--ease-out),
			border-color 0.18s var(--ease-out),
			box-shadow 0.18s var(--ease-out);
	}

	.picker-thumb {
		object-fit: cover;
		background: var(--bg-floating-solid);
	}

	.picker-fallback {
		display: flex;
		align-items: center;
		justify-content: center;
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 700;
	}

	/* Light, visible rarity glow on achievement picker rows */
	.picker-thumb.has-rarity-glow,
	.picker-fallback.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 46%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 30%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 20%, transparent);
	}

	.picker-thumb.has-rarity-glow[data-rarity='common'],
	.picker-fallback.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 24%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 14%, transparent);
	}

	.picker-thumb.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		),
	.picker-fallback.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 60%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 38%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 25%, transparent);
	}

	.picker-row:hover:not(:disabled) .picker-thumb.has-rarity-glow,
	.picker-row:hover:not(:disabled) .picker-fallback.has-rarity-glow {
		transform: scale(1.04);
		border-color: color-mix(in srgb, var(--rarity-color) 66%, transparent);
		box-shadow:
			0 0 13px color-mix(in srgb, var(--rarity-color) 42%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 28%, transparent);
	}

	.picker-row:hover:not(:disabled) .picker-thumb.has-rarity-glow[data-rarity='common'],
	.picker-row:hover:not(:disabled) .picker-fallback.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 36%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 20%, transparent);
	}

	.picker-row:hover:not(:disabled)
		.picker-thumb.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		),
	.picker-row:hover:not(:disabled)
		.picker-fallback.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 74%, transparent);
		box-shadow:
			0 0 15px color-mix(in srgb, var(--rarity-color) 50%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 32%, transparent);
	}

	.picker-row-info {
		display: flex;
		flex-direction: column;
		gap: 2px;
		flex: 1;
		min-width: 0;
	}

	.picker-row-title {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.picker-row-sub {
		font-size: 11.5px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.picker-gold-tag {
		font-size: 11.5px;
		font-weight: 700;
		color: var(--gold-bright);
		padding: 3px 9px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		border: 1px solid rgba(234, 179, 8, 0.32);
		flex-shrink: 0;
	}

	.picker-empty {
		padding: 36px 20px;
		text-align: center;
		color: var(--text-muted);
		font-size: 13px;
	}

	@keyframes toastIn {
		from {
			opacity: 0;
			transform: translateY(4px) scale(0.96);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	@keyframes pickerFadeIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes pickerScaleIn {
		from {
			opacity: 0;
			transform: scale(0.96) translateY(8px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.showcase-toast,
		.picker-overlay,
		.picker-modal {
			animation: none;
		}
	}

	/* Responsive */
	@media (max-width: 1120px) {
		.kpi-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.showcase-grid {
			grid-template-columns: 1fr;
		}
	}

	@media (max-width: 600px) {
		.kpi-grid {
			grid-template-columns: 1fr;
		}

		.cover-slots-grid {
			grid-template-columns: repeat(3, minmax(0, 1fr));
			gap: 10px;
		}
	}
</style>
