<script lang="ts">
	// src/routes/(app)/games/+page.svelte
	import { onMount, untrack, type Component } from 'svelte';
	import { get } from 'svelte/store';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { invoke } from '@tauri-apps/api/core';
	import HeroBanner from '$lib/components/HeroBanner.svelte';
	import CoverCard from '$lib/components/CoverCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import {
		games,
		librarySummary,
		loadGames,
		computeRemainingCompletionistHours,
		formatPlaytime,
		formatRemainingTimeHours,
		type Game
	} from '$lib/stores/Games.js';
	import {
		ensureHltbCache,
		fetchHltbForGame,
		hltbCache,
		prefetchHltbBatch
	} from '$lib/stores/dataCache.js';
	import {
		customArtwork,
		getGameCoverCandidates,
		getGameHeroCandidates,
		getGamePlatformLabel,
		isArtworkUrlFailed,
		markArtworkUrlFailed
	} from '$lib/stores/customArtwork.js';
	import { formatMediumDate } from '$lib/utils/dateFormat.js';
	import { selectedGameId, toggleGameFavorite } from '$lib/stores/selectedGame.js';
	import { runningGame } from '$lib/stores/runningGame.js';
	import { settingsOpen } from '$lib/stores/ui.js';
	import { i18n } from '$lib/stores/i18n.js';
	import {
		gameFilters,
		UNCATEGORIZED_COLLECTION,
		type LibraryFilterTab
	} from '$lib/stores/uiPreferences.js';

	type SortKey = 'date' | 'completion' | 'remaining_time' | 'name';

	const GRID_BATCH_SIZE = 48;
	const LIST_BATCH_SIZE = 60;

	let previewGameId = $state<string | null>(get(selectedGameId));
	let expandedGameId = $state<string | null>(null);
	let gridEl = $state<HTMLDivElement | null>(null);
	let inlinePreviewEl = $state<HTMLDivElement | null>(null);
	let gridCols = $state(1);
	let artworkModalOpen = $state(false);
	let ArtworkModalComp = $state<Component<{ game: Game; onclose: () => void }> | null>(null);
	let artworkModalLoading = false;
	let autoGrouping = $state(false);
	let failedUrlVersion = $state(0);
	let visibleLimit = $state(GRID_BATCH_SIZE);

	function isTauriRuntime(): boolean {
		return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
	}

	$effect(() => {
		if (artworkModalOpen && !ArtworkModalComp && !artworkModalLoading) {
			artworkModalLoading = true;
			void import('$lib/components/ArtworkModal.svelte')
				.then((mod) => {
					ArtworkModalComp = mod.default;
				})
				.catch((e) => {
					console.error('Failed to load ArtworkModal:', e);
				})
				.finally(() => {
					artworkModalLoading = false;
				});
		}
	});

	function observeLoadMore(node: HTMLElement) {
		if (typeof IntersectionObserver === 'undefined') return;
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((entry) => entry.isIntersecting)) {
					visibleLimit += activeDisplayMode === 'grid' ? GRID_BATCH_SIZE : LIST_BATCH_SIZE;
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

	onMount(() => {
		if (!isTauriRuntime()) return;
		let cancelled = false;

		void ensureHltbCache().then((cached) => {
			if (cancelled) return;
			const statsMap = get(librarySummary).statsById;
			const missingCandidates = get(games)
				.map((g) => {
					const st = statsMap.get(g.id);
					return {
						id: g.id,
						name: g.name,
						totalBase: st?.totalBase ?? 0,
						isPlatinum: st?.isPlatinum ?? false,
						progression: st?.progress.platinumPct ?? 0
					};
				})
				.filter((item) => item.totalBase > 0 && !item.isPlatinum && !cached[item.id])
				.sort((a, b) => b.progression - a.progression)
				.slice(0, 6)
				.map(({ id, name }) => ({ id, name }));

			if (missingCandidates.length > 0) {
				prefetchHltbBatch(missingCandidates, 6);
			}
		});

		return () => {
			cancelled = true;
		};
	});

	async function autoGroup() {
		if (autoGrouping || !isTauriRuntime()) return;
		autoGrouping = true;
		try {
			await invoke('auto_group_games');
			await loadGames();
		} catch (e) {
			console.error('Auto group failed:', e);
		} finally {
			autoGrouping = false;
		}
	}

	let gameStatsMap = $derived($librarySummary.statsById);

	function getRemainingHours(game: Game, isPlatinum: boolean): number | null {
		if (isPlatinum) return null;
		return computeRemainingCompletionistHours(
			$hltbCache[game.id]?.completionist_hours,
			game.playtime_seconds ?? 0
		);
	}

	let runningMatchedGame = $derived.by((): Game | null => {
		const rg = $runningGame;
		if (!rg) return null;
		if (rg.game_id) {
			const byId = $librarySummary.byId.get(rg.game_id);
			if (byId) return byId;
		}
		if (rg.app_id) {
			const bySteam = $librarySummary.bySteamId.get(rg.app_id);
			if (bySteam) return bySteam;
		}
		return null;
	});

	let collectionStats = $derived.by(() => {
		const tagCounts = new SvelteMap<string, number>();
		let uncategorizedCount = 0;
		for (const g of $games) {
			if (g.tags && g.tags.length > 0) {
				const uniqueTags = new SvelteSet(g.tags);
				for (const tag of uniqueTags) {
					tagCounts.set(tag, (tagCounts.get(tag) ?? 0) + 1);
				}
			} else {
				uncategorizedCount += 1;
			}
		}
		const tags = Array.from(tagCounts.keys()).sort((a, b) => a.localeCompare(b));
		return { tags, tagCounts, uncategorizedCount };
	});

	let tabCounts = $derived.by(() => {
		let favorites = 0;
		let completed = 0;
		let inProgress = 0;
		for (const g of $games) {
			const stats = gameStatsMap.get(g.id);
			if (g.is_favorite) favorites += 1;
			if (stats?.isPlatinum) completed += 1;
			else if ((stats?.unlockedAll ?? 0) > 0) inProgress += 1;
		}
		return {
			all: $games.length,
			favorites,
			completed,
			inProgress,
			collections: collectionStats.tags.length
		};
	});

	let activeLibraryTab = $derived<LibraryFilterTab>($gameFilters.libraryTab ?? 'all');

	let activeCollectionId = $derived.by((): string => {
		const c = $gameFilters.collection;
		if (c === 'all' || c === UNCATEGORIZED_COLLECTION) return c;
		return collectionStats.tagCounts.has(c) ? c : 'all';
	});

	let activeSortBy = $derived<SortKey>(
		$gameFilters.sortBy === 'date' ||
			$gameFilters.sortBy === 'completion' ||
			$gameFilters.sortBy === 'remaining_time' ||
			$gameFilters.sortBy === 'name'
			? $gameFilters.sortBy
			: 'name'
	);

	let activeDisplayMode = $derived<'grid' | 'list'>(
		$gameFilters.displayMode === 'list' ? 'list' : 'grid'
	);

	$effect(() => {
		void activeLibraryTab;
		void activeCollectionId;
		void activeSortBy;
		void $gameFilters.sortOrder;
		void $gameFilters.searchQuery;
		const mode = activeDisplayMode;
		visibleLimit = mode === 'grid' ? GRID_BATCH_SIZE : LIST_BATCH_SIZE;
	});

	let primaryFilterItems = $derived<FilterPillItem[]>([
		{ id: 'all', label: $i18n.t('library.filter.all'), count: tabCounts.all },
		{ id: 'favorites', label: $i18n.t('library.filter.favorites'), count: tabCounts.favorites },
		{ id: 'completed', label: $i18n.t('library.filter.completed'), count: tabCounts.completed },
		{
			id: 'in-progress',
			label: $i18n.t('library.filter.inProgress'),
			count: tabCounts.inProgress
		},
		{
			id: 'collections',
			label: $i18n.t('library.filter.collections'),
			count: tabCounts.collections
		}
	]);

	let collectionPillItems = $derived.by((): FilterPillItem[] => {
		const items: FilterPillItem[] = [
			{ id: 'all', label: $i18n.t('library.filter.all'), count: $games.length }
		];
		for (const tag of collectionStats.tags) {
			items.push({
				id: tag,
				label: tag,
				count: collectionStats.tagCounts.get(tag) ?? 0
			});
		}
		items.push({
			id: UNCATEGORIZED_COLLECTION,
			label: $i18n.t('library.uncategorized'),
			count: collectionStats.uncategorizedCount
		});
		return items;
	});

	let sortPillItems = $derived.by((): FilterPillItem[] => {
		const dir = $gameFilters.sortOrder === 'asc' ? '↑' : '↓';
		return [
			{
				id: 'date',
				label: $i18n.t('library.sort.recent'),
				suffix: activeSortBy === 'date' ? dir : undefined
			},
			{
				id: 'completion',
				label: $i18n.t('library.sort.progress'),
				suffix: activeSortBy === 'completion' ? dir : undefined
			},
			{
				id: 'remaining_time',
				label: $i18n.t('library.sort.hltb'),
				suffix: activeSortBy === 'remaining_time' ? dir : undefined
			},
			{
				id: 'name',
				label: $i18n.t('library.sort.az'),
				suffix: activeSortBy === 'name' ? dir : undefined
			}
		];
	});

	let autoGroupLabel = $derived(
		$i18n.t('collections.autoGroup').replace(/^\p{Extended_Pictographic}\s*/u, '')
	);

	let filteredGames = $derived.by((): Game[] => {
		let result = [...$games];
		const { sortOrder, searchQuery } = $gameFilters;

		const trimmedQuery = searchQuery.trim().toLowerCase();
		if (trimmedQuery) {
			result = result.filter((g) => {
				const st = gameStatsMap.get(g.id);
				if (st) return st.searchText.includes(trimmedQuery);
				return (
					(g.name || '').toLowerCase().includes(trimmedQuery) ||
					g.tags?.some((t) => t.toLowerCase().includes(trimmedQuery)) ||
					getGamePlatformLabel(g).toLowerCase().includes(trimmedQuery)
				);
			});
		}

		if (activeLibraryTab === 'favorites') {
			result = result.filter((g) => g.is_favorite);
		} else if (activeLibraryTab === 'completed') {
			result = result.filter((g) => gameStatsMap.get(g.id)?.isPlatinum ?? false);
		} else if (activeLibraryTab === 'in-progress') {
			result = result.filter((g) => {
				const stats = gameStatsMap.get(g.id);
				return Boolean(stats && !stats.isPlatinum && stats.unlockedAll > 0);
			});
		} else if (activeLibraryTab === 'collections') {
			if (activeCollectionId === UNCATEGORIZED_COLLECTION) {
				result = result.filter((g) => !g.tags || g.tags.length === 0);
			} else if (activeCollectionId !== 'all') {
				result = result.filter((g) => Boolean(g.tags?.includes(activeCollectionId)));
			}
		}

		// Read $hltbCache only when sorting by remaining_time so HLTB updates never re-sort other views
		const hltbSnapshot = activeSortBy === 'remaining_time' ? $hltbCache : null;

		result.sort((a, b) => {
			const statsA = gameStatsMap.get(a.id);
			const statsB = gameStatsMap.get(b.id);
			let cmp = 0;

			if (activeSortBy === 'remaining_time' && hltbSnapshot) {
				const remA = statsA?.isPlatinum
					? null
					: computeRemainingCompletionistHours(
							hltbSnapshot[a.id]?.completionist_hours,
							a.playtime_seconds ?? 0
						);
				const remB = statsB?.isPlatinum
					? null
					: computeRemainingCompletionistHours(
							hltbSnapshot[b.id]?.completionist_hours,
							b.playtime_seconds ?? 0
						);
				if (remA !== null && remB === null) return -1;
				if (remA === null && remB !== null) return 1;
				cmp =
					remA !== null && remB !== null ? remA - remB : (a.name || '').localeCompare(b.name || '');
			} else if (activeSortBy === 'name') {
				cmp = (a.name || '').localeCompare(b.name || '');
			} else if (activeSortBy === 'completion') {
				cmp = (statsA?.completionPct ?? 0) - (statsB?.completionPct ?? 0);
				if (cmp === 0) cmp = (statsA?.unlockedAll ?? 0) - (statsB?.unlockedAll ?? 0);
			} else if (activeSortBy === 'date') {
				cmp = (statsA?.lastUnlockedTs ?? 0) - (statsB?.lastUnlockedTs ?? 0);
			}

			if (cmp === 0) cmp = (a.name || '').localeCompare(b.name || '');

			return sortOrder === 'asc' ? cmp : -cmp;
		});

		return result;
	});

	let visibleGames = $derived(
		filteredGames.length > visibleLimit ? filteredGames.slice(0, visibleLimit) : filteredGames
	);
	let hasMoreGames = $derived(filteredGames.length > visibleLimit);

	let previewGame = $derived.by((): Game | null => {
		if (previewGameId) {
			const inFiltered = filteredGames.find((g) => g.id === previewGameId);
			if (inFiltered) return inFiltered;
		}
		if (filteredGames.length > 0) return filteredGames[0];
		if (previewGameId) {
			const inAll = $librarySummary.byId.get(previewGameId);
			if (inAll) return inAll;
		}
		return $games[0] ?? null;
	});

	let isPreviewRunning = $derived(
		Boolean(previewGame && runningMatchedGame && previewGame.id === runningMatchedGame.id)
	);

	$effect(() => {
		const game = previewGame;
		if (!game || !isTauriRuntime()) return;
		const id = game.id;
		const name = game.name;
		const alreadyCached = untrack(() => Boolean($hltbCache[id]));
		if (alreadyCached) return;
		void fetchHltbForGame(id, name, false);
	});

	let previewMetaParts = $derived.by((): string[] => {
		if (!previewGame) return [];
		const stats = gameStatsMap.get(previewGame.id);
		const parts: string[] = [getGamePlatformLabel(previewGame)];

		const unlocked = stats?.unlockedDisplay ?? 0;
		const total = stats?.totalDisplay ?? 0;
		const pct = stats?.completionPct ?? 0;
		parts.push(
			$i18n.t('objectives.roulette.reasonGameStarted', {
				unlocked,
				total,
				pct
			})
		);

		const remainingHours = getRemainingHours(previewGame, stats?.isPlatinum ?? false);
		if (remainingHours !== null) {
			parts.push(
				$i18n.t('objectives.remainingTimeBadge', {
					time: formatRemainingTimeHours(remainingHours)
				})
			);
		}

		return parts;
	});

	let hasActiveFilters = $derived(
		activeLibraryTab !== 'all' ||
			$gameFilters.searchQuery.trim().length > 0 ||
			activeCollectionId !== 'all'
	);

	function handleTabChange(id: string) {
		gameFilters.setTab(id as LibraryFilterTab);
	}

	function handleCollectionChange(id: string) {
		gameFilters.update((f) => ({
			...f,
			libraryTab: 'collections',
			collection: id
		}));
	}

	function handleSortChange(id: string) {
		const nextSort = id as SortKey;
		gameFilters.update((f) => {
			const currentSort: SortKey =
				f.sortBy === 'date' ||
				f.sortBy === 'completion' ||
				f.sortBy === 'remaining_time' ||
				f.sortBy === 'name'
					? f.sortBy
					: 'name';

			if (currentSort === nextSort) {
				return {
					...f,
					sortBy: nextSort,
					sortOrder: f.sortOrder === 'asc' ? 'desc' : 'asc'
				};
			}

			const defaultOrder: 'asc' | 'desc' =
				nextSort === 'date' || nextSort === 'completion' ? 'desc' : 'asc';

			return {
				...f,
				sortBy: nextSort,
				sortOrder: defaultOrder
			};
		});
	}

	function setDisplayMode(mode: 'grid' | 'list') {
		gameFilters.update((f) => ({ ...f, displayMode: mode }));
	}

	function prefersReducedMotion(): boolean {
		return (
			typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches
		);
	}

	function measureGridCols(el: HTMLDivElement): number {
		const raw = getComputedStyle(el).gridTemplateColumns.trim();
		if (!raw || raw === 'none') return 1;
		return Math.max(1, raw.split(/\s+/).filter(Boolean).length);
	}

	$effect(() => {
		const el = gridEl;
		if (!el || activeDisplayMode !== 'grid') return;
		gridCols = measureGridCols(el);
		const ro = new ResizeObserver(() => {
			gridCols = measureGridCols(el);
		});
		ro.observe(el);
		return () => ro.disconnect();
	});

	let expandedIdx = $derived(
		expandedGameId ? filteredGames.findIndex((g) => g.id === expandedGameId) : -1
	);

	let expandedGame = $derived(expandedIdx >= 0 ? (filteredGames[expandedIdx] ?? null) : null);

	$effect(() => {
		if (expandedIdx >= 0 && expandedIdx >= visibleLimit) {
			const batch = activeDisplayMode === 'grid' ? GRID_BATCH_SIZE : LIST_BATCH_SIZE;
			visibleLimit = expandedIdx + batch;
		}
	});

	let expandedRowEndIdx = $derived(
		activeDisplayMode === 'grid' && expandedIdx >= gridCols
			? Math.min(
					visibleGames.length - 1,
					Math.floor(expandedIdx / gridCols) * gridCols + gridCols - 1
				)
			: -1
	);

	$effect(() => {
		const id = expandedGameId;
		if (!id) return;
		const list = filteredGames;
		const mode = activeDisplayMode;
		const cols = gridCols;
		const idx = list.findIndex((g) => g.id === id);
		if (idx === -1 || (mode === 'grid' ? idx < cols : idx < 1)) {
			expandedGameId = null;
		}
	});

	$effect(() => {
		const id = expandedGameId;
		const el = inlinePreviewEl;
		if (!id || !el || typeof window === 'undefined') return;
		const raf = requestAnimationFrame(() => {
			el.scrollIntoView({
				behavior: prefersReducedMotion() ? 'auto' : 'smooth',
				block: 'nearest'
			});
		});
		return () => cancelAnimationFrame(raf);
	});

	function selectPreview(gameId: string, idx: number) {
		previewGameId = gameId;
		if (activeDisplayMode === 'grid') {
			if (idx < gridCols) {
				expandedGameId = null;
			} else {
				expandedGameId = expandedGameId === gameId ? null : gameId;
			}
		} else {
			if (idx === 0) {
				expandedGameId = null;
			} else {
				expandedGameId = expandedGameId === gameId ? null : gameId;
			}
		}
	}

	function handleWindowKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape' && expandedGameId && !artworkModalOpen) {
			expandedGameId = null;
		}
	}

	function openGame(gameId: string) {
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function resetFilters() {
		gameFilters.reset();
	}

	function formatDate(timestamp: number): string {
		return formatMediumDate(timestamp, $i18n.locale);
	}

	function markFailedArtwork(url: string) {
		markArtworkUrlFailed(url);
		failedUrlVersion += 1;
	}

	function getListCoverUrl(game: Game): string {
		void failedUrlVersion;
		const candidates = getGameCoverCandidates(game, $customArtwork[game.id]);
		for (const url of candidates) {
			if (!isArtworkUrlFailed(url)) return url;
		}
		return '';
	}

	function getInlineHeroUrl(game: Game): string {
		void failedUrlVersion;
		const candidates = getGameHeroCandidates(game, $customArtwork[game.id]);
		for (const url of candidates) {
			if (!isArtworkUrlFailed(url)) return url;
		}
		return '';
	}

	function getMonogram(title: string): string {
		const words = (title || 'G').trim().split(/\s+/).filter(Boolean);
		if (words.length >= 2) return `${words[0][0]}${words[1][0]}`.toUpperCase();
		return (words[0] || 'G').slice(0, 2).toUpperCase();
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<main class="library-page">
	<HeroBanner
		game={previewGame}
		metaParts={previewMetaParts}
		tags={previewGame?.tags ?? []}
		isRunning={isPreviewRunning}
		compact={true}
	>
		{#snippet actions()}
			{#if previewGame}
				<button type="button" class="hero-cta-primary" onclick={() => openGame(previewGame.id)}>
					<span>{$i18n.t('hero.viewGame')}</span>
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
						<line x1="5" y1="12" x2="19" y2="12" />
						<polyline points="12 5 19 12 12 19" />
					</svg>
				</button>

				<button
					type="button"
					class="hero-icon-btn"
					class:is-favorited={previewGame.is_favorite}
					aria-pressed={previewGame.is_favorite}
					aria-label={$i18n.t(
						previewGame.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
					)}
					title={$i18n.t(
						previewGame.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
					)}
					onclick={() => void toggleGameFavorite(previewGame.id)}
				>
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill={previewGame.is_favorite ? 'currentColor' : 'none'}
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
				</button>

				<button
					type="button"
					class="hero-icon-btn"
					aria-label={$i18n.t('hero.customizeArtwork')}
					title={$i18n.t('hero.customizeArtwork')}
					onclick={() => (artworkModalOpen = true)}
				>
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<rect x="3" y="3" width="18" height="18" rx="3" />
						<circle cx="8.5" cy="8.5" r="1.5" />
						<path d="M21 15l-5-5L5 21" />
					</svg>
				</button>
			{/if}
		{/snippet}

		{#snippet empty()}
			<div class="empty-hero">
				<h1 class="empty-hero-title">{$i18n.t('topbar.library')}</h1>
				<p class="empty-hero-desc">{$i18n.t('home.noGamesYet')}</p>
				<div class="empty-hero-actions">
					<button type="button" class="hero-cta-primary" onclick={() => settingsOpen.set(true)}>
						<span>{$i18n.t('nav.settings')}</span>
					</button>
				</div>
			</div>
		{/snippet}
	</HeroBanner>

	<div class="library-body">
		<section class="controls-section" aria-label={$i18n.t('topbar.library')}>
			<div class="filter-bar">
				<div class="filter-bar-left">
					<FilterPills
						items={primaryFilterItems}
						activeId={activeLibraryTab}
						onchange={handleTabChange}
						ariaLabel={$i18n.t('topbar.library')}
					/>
				</div>

				<div class="filter-bar-right">
					<div class="search-field">
						<svg
							class="search-icon"
							width="14"
							height="14"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2"
							stroke-linecap="round"
							aria-hidden="true"
						>
							<circle cx="11" cy="11" r="7" />
							<line x1="20" y1="20" x2="16.2" y2="16.2" />
						</svg>
						<input
							type="text"
							class="search-input"
							placeholder={$i18n.t('library.searchPlaceholder')}
							aria-label={$i18n.t('library.searchPlaceholder')}
							bind:value={$gameFilters.searchQuery}
						/>
						{#if $gameFilters.searchQuery}
							<button
								type="button"
								class="search-clear"
								aria-label={$i18n.t('button.close')}
								onclick={() => ($gameFilters.searchQuery = '')}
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
						{/if}
					</div>

					<FilterPills
						items={sortPillItems}
						activeId={activeSortBy}
						onchange={handleSortChange}
						size="sm"
						ariaLabel={$i18n.t('games.sort.label')}
					/>

					<div class="view-switch" role="group" aria-label={$i18n.t('games.view.grid')}>
						<button
							type="button"
							class="view-btn"
							class:active={activeDisplayMode === 'grid'}
							aria-pressed={activeDisplayMode === 'grid'}
							aria-label={$i18n.t('games.view.grid')}
							title={$i18n.t('games.view.grid')}
							onclick={() => setDisplayMode('grid')}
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
								<rect x="3" y="3" width="7" height="7" rx="1" />
								<rect x="14" y="3" width="7" height="7" rx="1" />
								<rect x="3" y="14" width="7" height="7" rx="1" />
								<rect x="14" y="14" width="7" height="7" rx="1" />
							</svg>
						</button>
						<button
							type="button"
							class="view-btn"
							class:active={activeDisplayMode === 'list'}
							aria-pressed={activeDisplayMode === 'list'}
							aria-label={$i18n.t('games.view.list')}
							title={$i18n.t('games.view.list')}
							onclick={() => setDisplayMode('list')}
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
								<line x1="8" y1="6" x2="21" y2="6" />
								<line x1="8" y1="12" x2="21" y2="12" />
								<line x1="8" y1="18" x2="21" y2="18" />
								<line x1="3" y1="6" x2="3.01" y2="6" />
								<line x1="3" y1="12" x2="3.01" y2="12" />
								<line x1="3" y1="18" x2="3.01" y2="18" />
							</svg>
						</button>
					</div>
				</div>
			</div>

			{#if activeLibraryTab === 'collections'}
				<div class="collections-strip">
					<FilterPills
						items={collectionPillItems}
						activeId={activeCollectionId}
						onchange={handleCollectionChange}
						size="sm"
						ariaLabel={$i18n.t('library.filter.collections')}
					/>

					<button
						type="button"
						class="auto-group-btn"
						disabled={autoGrouping}
						title={$i18n.t('collections.autoGroupTitle')}
						onclick={() => void autoGroup()}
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
							<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z" />
						</svg>
						<span>{autoGroupLabel}</span>
					</button>
				</div>
			{/if}

			<div class="results-row">
				<span class="results-count tabular-nums">
					{$i18n.t('games.results', { count: filteredGames.length })}
				</span>
				{#if hasActiveFilters}
					<button type="button" class="reset-link" onclick={resetFilters}>
						{$i18n.t('games.reset')}
					</button>
				{/if}
			</div>
		</section>

		{#if filteredGames.length === 0}
			<div class="empty-results">
				<p class="empty-results-text">
					{$games.length === 0
						? $i18n.t('home.noGamesYet')
						: $i18n.t('games.results', { count: 0 })}
				</p>
				{#if hasActiveFilters}
					<button type="button" class="reset-pill-btn" onclick={resetFilters}>
						{$i18n.t('games.reset')}
					</button>
				{/if}
			</div>
		{:else if activeDisplayMode === 'grid'}
			<div class="games-grid" bind:this={gridEl}>
				{#each visibleGames as game, idx (game.id)}
					{@const stats = gameStatsMap.get(game.id)}
					<CoverCard
						{game}
						pct={stats?.completionPct ?? 0}
						isPlatinum={stats?.isPlatinum ?? false}
						unlockedCount={stats?.unlockedDisplay}
						totalCount={stats?.totalDisplay}
						selected={previewGame?.id === game.id}
						showMeta={true}
						size="grid"
						onclick={() => selectPreview(game.id, idx)}
						ondblclick={() => openGame(game.id)}
					/>

					{#if idx === expandedRowEndIdx && expandedGame}
						{@const expStats = gameStatsMap.get(expandedGame.id)}
						{@const expPct = expStats?.isPlatinum ? 100 : (expStats?.completionPct ?? 0)}
						{@const expGold = Boolean(expStats?.isPlatinum || expPct >= 100)}
						{@const expHero = getInlineHeroUrl(expandedGame)}
						{@const expCover = getListCoverUrl(expandedGame)}
						{@const expPlaytime =
							(expandedGame.playtime_seconds ?? 0) > 0
								? formatPlaytime(expandedGame.playtime_seconds)
								: $i18n.t('games.neverPlayed')}
						{@const expRemHours = getRemainingHours(expandedGame, expStats?.isPlatinum ?? false)}
						{@const expRemaining =
							expRemHours != null ? formatRemainingTimeHours(expRemHours) : null}
						{#key expandedGame.id}
							<div
								class="inline-game-preview"
								bind:this={inlinePreviewEl}
								role="region"
								aria-label={expandedGame.name || expandedGame.id}
							>
								{#if expHero}
									<img
										src={expHero}
										alt=""
										class="inline-preview-bg"
										decoding="async"
										aria-hidden="true"
										onerror={() => markFailedArtwork(expHero)}
									/>
								{/if}
								<div class="inline-preview-scrim" aria-hidden="true"></div>

								<button
									type="button"
									class="inline-preview-close"
									aria-label={$i18n.t('button.close')}
									title={$i18n.t('button.close')}
									onclick={() => (expandedGameId = null)}
								>
									<svg
										width="14"
										height="14"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2.2"
										stroke-linecap="round"
										aria-hidden="true"
									>
										<line x1="18" y1="6" x2="6" y2="18" />
										<line x1="6" y1="6" x2="18" y2="18" />
									</svg>
								</button>

								<div class="inline-preview-content">
									<div class="inline-preview-cover">
										{#if expCover}
											<img
												src={expCover}
												alt={expandedGame.name || expandedGame.id}
												decoding="async"
												onerror={() => markFailedArtwork(expCover)}
											/>
										{:else}
											<span class="inline-preview-fallback" aria-hidden="true">
												{getMonogram(expandedGame.name || expandedGame.id)}
											</span>
										{/if}
									</div>

									<div class="inline-preview-main">
										<div class="inline-preview-heading">
											<h3 class="inline-preview-title">
												{expandedGame.name || expandedGame.id}
											</h3>
											<div class="inline-preview-pills">
												<span class="inline-pill">{getGamePlatformLabel(expandedGame)}</span>
												{#if expandedGame.tags && expandedGame.tags.length > 0}
													{#each expandedGame.tags.slice(0, 4) as tag (tag)}
														<span class="inline-pill is-tag">{tag}</span>
													{/each}
												{/if}
											</div>
										</div>

										<div class="inline-preview-progress">
											<div class="inline-progress-track" aria-hidden="true">
												<div
													class="inline-progress-fill"
													class:is-gold={expGold}
													style:width="{expPct}%"
													style:min-width={expPct > 0 ? '5px' : '0'}
												></div>
											</div>
											<span class="inline-progress-label tabular-nums" class:is-gold={expGold}>
												{expStats?.unlockedDisplay ?? 0}/{expStats?.totalDisplay ?? 0} · {Math.round(
													expPct
												)}%
											</span>
										</div>

										<div class="inline-preview-footer">
											<div class="inline-preview-stats tabular-nums">
												<span class="inline-stat">
													<span class="inline-stat-label">{$i18n.t('game.playtime')}</span>
													<span class="inline-stat-val">{expPlaytime}</span>
												</span>
												{#if expRemaining}
													<span class="inline-stat">
														<span class="inline-stat-label">{$i18n.t('game.hltbRemaining')}</span>
														<span class="inline-stat-val">~{expRemaining}</span>
													</span>
												{/if}
											</div>

											<div class="inline-preview-actions">
												<button
													type="button"
													class="hero-cta-primary"
													onclick={() => openGame(expandedGame.id)}
												>
													<span>{$i18n.t('hero.viewGame')}</span>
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
														<line x1="5" y1="12" x2="19" y2="12" />
														<polyline points="12 5 19 12 12 19" />
													</svg>
												</button>

												<button
													type="button"
													class="hero-icon-btn"
													class:is-favorited={expandedGame.is_favorite}
													aria-pressed={expandedGame.is_favorite}
													aria-label={$i18n.t(
														expandedGame.is_favorite
															? 'games.action.removeFavorite'
															: 'games.action.addFavorite'
													)}
													title={$i18n.t(
														expandedGame.is_favorite
															? 'games.action.removeFavorite'
															: 'games.action.addFavorite'
													)}
													onclick={() => void toggleGameFavorite(expandedGame.id)}
												>
													<svg
														width="16"
														height="16"
														viewBox="0 0 24 24"
														fill={expandedGame.is_favorite ? 'currentColor' : 'none'}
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
												</button>
											</div>
										</div>
									</div>
								</div>
							</div>
						{/key}
					{/if}
				{/each}
			</div>
			{#if hasMoreGames}
				<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
			{/if}
		{:else}
			<div class="games-list" role="list">
				{#each visibleGames as game, idx (game.id)}
					{@const stats = gameStatsMap.get(game.id)}
					{@const pct = stats?.completionPct ?? 0}
					{@const isPlatinum = stats?.isPlatinum ?? false}
					{@const coverUrl = getListCoverUrl(game)}
					{@const isExpanded = idx >= 1 && expandedGameId === game.id}
					<button
						type="button"
						class="list-row"
						class:is-selected={previewGame?.id === game.id}
						class:is-completed={isPlatinum}
						aria-pressed={previewGame?.id === game.id}
						onclick={() => selectPreview(game.id, idx)}
						ondblclick={() => openGame(game.id)}
					>
						<div class="list-cover">
							{#if coverUrl}
								<img
									src={coverUrl}
									alt={game.name || game.id}
									loading="lazy"
									decoding="async"
									onerror={() => markFailedArtwork(coverUrl)}
								/>
							{:else}
								<span class="list-cover-fallback" aria-hidden="true">
									{getMonogram(game.name || game.id)}
								</span>
							{/if}
						</div>

						<div class="list-title-col">
							<span class="list-title">{game.name || game.id}</span>
						</div>

						<span class="list-platform">{getGamePlatformLabel(game)}</span>

						<div class="list-progress">
							<div class="list-progress-track" aria-hidden="true">
								<div
									class="list-progress-fill"
									class:is-gold={isPlatinum || pct >= 100}
									style:width="{isPlatinum ? 100 : pct}%"
									style:min-width={(isPlatinum ? 100 : pct) > 0 ? '5px' : '0'}
								></div>
							</div>
							<span class="list-pct tabular-nums" class:is-gold={isPlatinum || pct >= 100}>
								{Math.round(isPlatinum ? 100 : pct)}%
							</span>
						</div>

						<span class="list-date tabular-nums">
							{formatDate(stats?.lastUnlockedTs ?? 0)}
						</span>
					</button>

					{#if isExpanded}
						{@const listPct = isPlatinum ? 100 : pct}
						{@const listGold = Boolean(isPlatinum || listPct >= 100)}
						{@const listPlaytime =
							(game.playtime_seconds ?? 0) > 0
								? formatPlaytime(game.playtime_seconds)
								: $i18n.t('games.neverPlayed')}
						{@const listRemHours = getRemainingHours(game, isPlatinum)}
						{@const listRemaining =
							listRemHours != null ? formatRemainingTimeHours(listRemHours) : null}
						{#key game.id}
							<div
								class="inline-list-preview"
								bind:this={inlinePreviewEl}
								role="region"
								aria-label={game.name || game.id}
							>
								<div class="inline-list-meta">
									<div class="inline-preview-pills">
										<span class="inline-pill">{getGamePlatformLabel(game)}</span>
										<span class="inline-pill tabular-nums">{listPlaytime}</span>
										{#if listRemaining}
											<span class="inline-pill tabular-nums">~{listRemaining}</span>
										{/if}
									</div>
									<div class="inline-preview-progress is-compact">
										<div class="inline-progress-track" aria-hidden="true">
											<div
												class="inline-progress-fill"
												class:is-gold={listGold}
												style:width="{listPct}%"
												style:min-width={listPct > 0 ? '5px' : '0'}
											></div>
										</div>
										<span class="inline-progress-label tabular-nums" class:is-gold={listGold}>
											{stats?.unlockedDisplay ?? 0}/{stats?.totalDisplay ?? 0} · {Math.round(
												listPct
											)}%
										</span>
									</div>
								</div>

								<div class="inline-preview-actions">
									<button
										type="button"
										class="hero-cta-primary is-sm"
										onclick={() => openGame(game.id)}
									>
										<span>{$i18n.t('hero.viewGame')}</span>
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
											<line x1="5" y1="12" x2="19" y2="12" />
											<polyline points="12 5 19 12 12 19" />
										</svg>
									</button>

									<button
										type="button"
										class="hero-icon-btn is-sm"
										class:is-favorited={game.is_favorite}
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
											width="15"
											height="15"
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
									</button>

									<button
										type="button"
										class="inline-list-close"
										aria-label={$i18n.t('button.close')}
										title={$i18n.t('button.close')}
										onclick={() => (expandedGameId = null)}
									>
										<svg
											width="13"
											height="13"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2.2"
											stroke-linecap="round"
											aria-hidden="true"
										>
											<line x1="18" y1="6" x2="6" y2="18" />
											<line x1="6" y1="6" x2="18" y2="18" />
										</svg>
									</button>
								</div>
							</div>
						{/key}
					{/if}
				{/each}
			</div>
			{#if hasMoreGames}
				<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
			{/if}
		{/if}
	</div>
</main>

{#if artworkModalOpen && previewGame && ArtworkModalComp}
	<ArtworkModalComp game={previewGame} onclose={() => (artworkModalOpen = false)} />
{/if}

<style>
	.library-page {
		display: flex;
		flex-direction: column;
		width: 100%;
		flex: 1 0 auto;
		background: var(--bg-base);
	}

	/* ── Hero Actions & Empty State ── */
	.hero-cta-primary {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 40px;
		padding: 0 20px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13.5px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.hero-cta-primary.is-sm {
		height: 34px;
		padding: 0 15px;
		font-size: 12.5px;
		gap: 6px;
	}

	.hero-cta-primary svg {
		transition: transform var(--dur-fast) var(--ease-out);
	}

	.hero-cta-primary:hover {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.hero-cta-primary:hover svg {
		transform: translateX(3px);
	}

	.hero-cta-primary:active {
		transform: translateY(0) scale(0.98);
	}

	.hero-icon-btn {
		width: 40px;
		height: 40px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating);
		backdrop-filter: blur(16px);
		-webkit-backdrop-filter: blur(16px);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.hero-icon-btn.is-sm {
		width: 34px;
		height: 34px;
	}

	.hero-icon-btn:hover {
		color: var(--text-primary);
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
		transform: translateY(-1px);
	}

	.hero-icon-btn.is-favorited,
	.hero-icon-btn.is-favorited:hover {
		color: var(--accent);
		border-color: var(--accent-border);
		background: var(--accent-soft);
	}

	.empty-hero {
		display: flex;
		flex-direction: column;
		gap: 10px;
		max-width: 520px;
	}

	.empty-hero-title {
		font-size: clamp(28px, 3.6vw, 42px);
		font-weight: 800;
		letter-spacing: -0.03em;
		color: var(--text-primary);
		margin: 0;
	}

	.empty-hero-desc {
		font-size: 14px;
		color: var(--text-secondary);
		margin: 0;
	}

	.empty-hero-actions {
		margin-top: 8px;
		display: flex;
		gap: 10px;
	}

	/* ── Main Library Container ── */
	.library-body {
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: 6px var(--page-gutter) 48px;
		display: flex;
		flex-direction: column;
		gap: 20px;
	}

	/* ── Controls & Filter Bar ── */
	.controls-section {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}

	.filter-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.filter-bar-left {
		display: flex;
		align-items: center;
		min-width: 0;
		max-width: 100%;
	}

	.filter-bar-right {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		min-width: 0;
	}

	.search-field {
		position: relative;
		display: inline-flex;
		align-items: center;
		height: 38px;
		width: 210px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		padding: 0 12px;
		gap: 8px;
		transition: border-color 0.16s var(--ease-out);
	}

	.search-field:focus-within {
		border-color: var(--border-hover);
	}

	.search-icon {
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.search-input {
		flex: 1;
		min-width: 0;
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: 12.5px;
		outline: none;
	}

	.search-input::placeholder {
		color: var(--text-muted);
	}

	.search-clear {
		width: 20px;
		height: 20px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-muted);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.search-clear:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.view-switch {
		display: inline-flex;
		align-items: center;
		gap: 2px;
		padding: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
	}

	.view-btn {
		width: 28px;
		height: 28px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.view-btn:hover:not(.active) {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.view-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
	}

	/* ── Secondary Collections Strip ── */
	.collections-strip {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
	}

	.auto-group-btn {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 38px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 500;
		cursor: pointer;
		white-space: nowrap;
		transition:
			color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out);
	}

	.auto-group-btn:hover:not(:disabled) {
		color: var(--text-primary);
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	.auto-group-btn:disabled {
		opacity: 0.55;
		cursor: wait;
	}

	.results-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		min-height: 20px;
	}

	.results-count {
		font-size: 12px;
		color: var(--text-muted);
	}

	.reset-link {
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 500;
		cursor: pointer;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		transition:
			color 0.14s var(--ease-out),
			background 0.14s var(--ease-out);
	}

	.reset-link:hover {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	/* ── Empty State ── */
	.empty-results {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 14px;
		padding: 56px 20px;
		border-radius: var(--radius-lg);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		text-align: center;
	}

	.empty-results-text {
		font-size: 13.5px;
		color: var(--text-muted);
		margin: 0;
	}

	.reset-pill-btn {
		height: 34px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-primary);
		font-size: 12.5px;
		font-weight: 500;
		cursor: pointer;
		transition: border-color 0.16s var(--ease-out);
	}

	.reset-pill-btn:hover {
		border-color: var(--border-hover);
	}

	/* ── Grid Mode (2:3 CoverCards) ── */
	.games-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(156px, 1fr));
		gap: 22px 18px;
		align-items: start;
		padding: 4px 0 12px;
	}

	@keyframes drawerIn {
		from {
			opacity: 0;
			transform: translateY(-8px) scale(0.99);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	/* ── Inline Game Preview Card (Grid Row 2+) ── */
	.inline-game-preview {
		grid-column: 1 / -1;
		position: relative;
		overflow: hidden;
		border-radius: var(--radius-lg);
		border: 1px solid var(--accent-border);
		background: var(--bg-surface);
		box-shadow: var(--shadow-floating);
		animation: drawerIn var(--dur-med) var(--ease-out) both;
	}

	.inline-preview-bg {
		position: absolute;
		inset: -16px;
		width: calc(100% + 32px);
		height: calc(100% + 32px);
		object-fit: cover;
		object-position: center 26%;
		filter: blur(20px) saturate(1.1);
		opacity: 0.32;
		pointer-events: none;
		user-select: none;
	}

	:global([data-theme='light']) .inline-preview-bg {
		opacity: 0.2;
	}

	.inline-preview-scrim {
		position: absolute;
		inset: 0;
		background: linear-gradient(
			90deg,
			var(--bg-surface) 0%,
			color-mix(in srgb, var(--bg-surface) 88%, transparent) 44%,
			color-mix(in srgb, var(--bg-surface) 74%, transparent) 100%
		);
		pointer-events: none;
	}

	.inline-preview-close {
		position: absolute;
		top: 12px;
		right: 12px;
		z-index: 3;
		width: 30px;
		height: 30px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating);
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.inline-preview-close:hover {
		color: var(--text-primary);
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: scale(1.06);
	}

	.inline-preview-content {
		position: relative;
		z-index: 2;
		display: flex;
		align-items: stretch;
		gap: 22px;
		padding: 20px 56px 20px 20px;
	}

	.inline-preview-cover {
		width: 108px;
		aspect-ratio: 2 / 3;
		border-radius: var(--radius-md);
		overflow: hidden;
		background: var(--bg-floating-solid);
		box-shadow:
			0 0 0 1px var(--border-hover),
			var(--shadow-cover);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.inline-preview-cover img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center;
		display: block;
	}

	.inline-preview-fallback {
		width: 100%;
		height: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		font-size: 26px;
		font-weight: 800;
		letter-spacing: -0.04em;
		color: rgba(255, 255, 255, 0.24);
		background: linear-gradient(160deg, #2a2a2a 0%, #171717 100%);
	}

	:global([data-theme='light']) .inline-preview-fallback {
		color: rgba(24, 24, 27, 0.22);
		background: linear-gradient(160deg, var(--bg-surface-elevated) 0%, #dcdce0 100%);
	}

	.inline-preview-main {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		gap: 14px;
	}

	.inline-preview-heading {
		display: flex;
		flex-direction: column;
		gap: 8px;
		min-width: 0;
	}

	.inline-preview-title {
		font-size: clamp(18px, 2vw, 24px);
		font-weight: 700;
		letter-spacing: -0.02em;
		line-height: 1.15;
		color: var(--text-primary);
		margin: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
	}

	.inline-preview-pills {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	.inline-pill {
		display: inline-flex;
		align-items: center;
		height: 24px;
		padding: 0 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		white-space: nowrap;
	}

	.inline-pill.is-tag {
		background: color-mix(in srgb, var(--accent) 14%, var(--bg-surface));
		border-color: var(--accent-border);
		color: var(--text-primary);
	}

	.inline-preview-progress {
		display: flex;
		align-items: center;
		gap: 12px;
		max-width: 520px;
		min-width: 0;
	}

	.inline-preview-progress.is-compact {
		min-width: 180px;
		max-width: 280px;
		flex: 1;
	}

	.inline-progress-track {
		flex: 1;
		height: 5px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 13%, transparent);
		overflow: hidden;
	}

	.inline-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.inline-progress-fill.is-gold {
		background: var(--gold-bright);
	}

	.inline-progress-label {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.inline-progress-label.is-gold {
		color: var(--gold-bright);
	}

	:global([data-theme='light']) .inline-progress-label.is-gold {
		color: var(--gold);
	}

	.inline-preview-footer {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 14px;
	}

	.inline-preview-stats {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 20px;
	}

	.inline-stat {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.inline-stat-label {
		font-size: 10px;
		font-weight: 600;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.inline-stat-val {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.inline-preview-actions {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}

	/* ── List Mode (Minimalist Horizontal Rows) ── */
	.games-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
		padding: 2px 0 12px;
	}

	.list-row {
		width: 100%;
		display: grid;
		grid-template-columns: 36px minmax(0, 1fr) 120px 180px 110px;
		align-items: center;
		gap: 16px;
		padding: 8px 14px 8px 10px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: inherit;
		text-align: left;
		cursor: pointer;
		content-visibility: auto;
		contain-intrinsic-size: 0 72px;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.load-more-sentinel {
		width: 100%;
		height: 1px;
		pointer-events: none;
	}

	.list-row:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.list-row.is-selected {
		background: var(--bg-surface-elevated);
		border-color: var(--accent);
		box-shadow: 0 0 0 1px var(--accent);
	}

	.list-row.is-selected.is-completed {
		border-color: var(--gold);
		box-shadow: 0 0 0 1px var(--gold);
	}

	.list-cover {
		width: 36px;
		aspect-ratio: 2 / 3;
		border-radius: 6px;
		overflow: hidden;
		background: var(--bg-floating-solid);
		box-shadow: 0 0 0 1px var(--border-subtle);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.list-cover img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center;
		display: block;
	}

	.list-cover-fallback {
		font-size: 11px;
		font-weight: 700;
		color: var(--text-secondary);
	}

	.list-title-col {
		min-width: 0;
		display: flex;
		align-items: center;
	}

	.list-title {
		min-width: 0;
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.list-platform {
		font-size: 12px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.list-progress {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}

	.list-progress-track {
		flex: 1;
		height: 5px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 13%, transparent);
		overflow: hidden;
	}

	.list-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-med) var(--ease-out);
	}

	.list-progress-fill.is-gold {
		background: var(--gold-bright);
	}

	.list-pct {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
		min-width: 38px;
		flex-shrink: 0;
		text-align: right;
	}

	.list-pct.is-gold {
		color: var(--gold-bright);
	}

	:global([data-theme='light']) .list-pct.is-gold {
		color: var(--gold);
	}

	.list-date {
		font-size: 12px;
		color: var(--text-muted);
		text-align: right;
		white-space: nowrap;
	}

	/* ── Inline List Preview Drawer (List Row 2+) ── */
	.inline-list-preview {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 14px;
		padding: 12px 14px 12px 16px;
		margin-top: -2px;
		border-radius: var(--radius-md);
		border: 1px solid var(--accent-border);
		background: var(--bg-surface-elevated);
		box-shadow: var(--shadow-floating);
		animation: drawerIn var(--dur-med) var(--ease-out) both;
	}

	.inline-list-meta {
		flex: 1;
		min-width: 240px;
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 12px 16px;
	}

	.inline-list-close {
		width: 30px;
		height: 30px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out);
	}

	.inline-list-close:hover {
		color: var(--text-primary);
		background: var(--surface-hover);
		border-color: var(--border-hover);
	}

	@media (prefers-reduced-transparency: reduce) {
		.hero-icon-btn.is-favorited,
		.hero-icon-btn.is-favorited:hover {
			background: color-mix(in srgb, var(--accent) 16%, var(--bg-surface));
		}

		.inline-preview-bg {
			opacity: 0.14;
		}

		:global([data-theme='light']) .inline-preview-bg {
			opacity: 0.08;
		}

		.inline-preview-scrim {
			background: linear-gradient(
				90deg,
				var(--bg-surface) 0%,
				color-mix(in srgb, var(--bg-surface) 94%, transparent) 44%,
				color-mix(in srgb, var(--bg-surface) 88%, transparent) 100%
			);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.inline-game-preview,
		.inline-list-preview {
			animation: none;
		}

		.hero-cta-primary,
		.hero-cta-primary svg,
		.hero-icon-btn,
		.inline-preview-close,
		.inline-progress-fill,
		.list-row,
		.list-progress-fill,
		.inline-list-close {
			transition: none;
		}

		.hero-cta-primary:hover,
		.hero-cta-primary:hover svg,
		.hero-cta-primary:active,
		.hero-icon-btn:hover,
		.inline-preview-close:hover,
		.list-row:hover {
			transform: none;
		}
	}

	@media (max-width: 820px) {
		.search-field {
			width: 100%;
		}

		.inline-preview-content {
			flex-direction: column;
			padding: 18px;
		}

		.inline-preview-cover {
			width: 84px;
		}

		.list-row {
			grid-template-columns: 36px minmax(0, 1fr) 130px;
		}

		.list-platform,
		.list-date {
			display: none;
		}
	}
</style>
