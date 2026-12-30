<script lang="ts">
	// src/routes/(app)/+page.svelte
	import { onMount, untrack } from 'svelte';
	import { SvelteMap } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { invoke } from '@tauri-apps/api/core';
	import { open } from '@tauri-apps/plugin-shell';
	import HeroBanner from '$lib/components/HeroBanner.svelte';
	import CoverCard from '$lib/components/CoverCard.svelte';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import AchievementRow from '$lib/components/AchievementRow.svelte';
	import {
		games,
		computeGameProgress,
		computeRemainingCompletionistHours,
		formatRemainingTimeHours,
		getGameCompletionPct,
		getGameHeaderUrl,
		getRarityCssVar,
		getRarityTier7,
		profileRank,
		RARITY_TIERS_7,
		totalCompletedGames,
		totalUnlockedAchievements,
		type Achievement,
		type Game,
		type HltbData,
		type RarityTier7
	} from '$lib/stores/Games.js';
	import { getGamePlatformLabel, getUserInitials } from '$lib/stores/customArtwork.js';
	import { selectedGameId, toggleGameFavorite } from '$lib/stores/selectedGame.js';
	import { runningGame } from '$lib/stores/runningGame.js';
	import { steamUser } from '$lib/stores/user.js';
	import { settings } from '$lib/stores/settings.js';
	import { achievementJumpIntent, settingsOpen } from '$lib/stores/ui.js';
	import { i18n, rarityLabelByIndex } from '$lib/stores/i18n.js';

	type HomeGameStats = {
		completionPct: number;
		isPlatinum: boolean;
		unlockedDisplay: number;
		totalDisplay: number;
		lastUnlockedTs: number;
		hasAnyUnlock: boolean;
	};

	type RecentAchievementItem = {
		ach: Achievement;
		gameId: string;
		gameName: string;
		fallbackIcon: string;
	};

	let featuredGameId = $state<string | null>(null);
	let hltbMap = $state<Record<string, HltbData>>({});
	const attemptedHltbIds: Record<string, true> = {};

	let carouselEl = $state<HTMLDivElement | null>(null);
	let carouselCardWidth = $state(144);
	let carouselVisibleCount = 6;
	let canScrollCarousel = $state(false);
	let canScrollLeft = $state(false);
	let canScrollRight = $state(false);

	const CAROUSEL_GAP = 16;
	const CAROUSEL_PAD_X = 8;

	function updateCarouselScrollState(el: HTMLDivElement) {
		const maxScroll = Math.max(0, el.scrollWidth - el.clientWidth);
		canScrollCarousel = maxScroll > 1;
		canScrollLeft = el.scrollLeft > 1;
		canScrollRight = el.scrollLeft < maxScroll - 1;
	}

	function measureCarousel(el: HTMLDivElement) {
		const width = el.clientWidth;
		if (width <= 0) return;
		const innerW = Math.max(240, width - CAROUSEL_PAD_X * 2);
		const visibleCount = Math.max(2, Math.floor((innerW + CAROUSEL_GAP) / (140 + CAROUSEL_GAP)));
		const cardWidth =
			Math.floor(((innerW - (visibleCount - 1) * CAROUSEL_GAP) / visibleCount) * 10) / 10;
		carouselVisibleCount = visibleCount;
		carouselCardWidth = cardWidth;
		requestAnimationFrame(() => updateCarouselScrollState(el));
	}

	function prefersReducedMotion(): boolean {
		return (
			typeof window !== 'undefined' && window.matchMedia('(prefers-reduced-motion: reduce)').matches
		);
	}

	function scrollCarouselByPage(dir: -1 | 1) {
		const el = carouselEl;
		if (!el) return;
		const step = Math.max(
			carouselCardWidth + CAROUSEL_GAP,
			Math.floor(carouselVisibleCount * (carouselCardWidth + CAROUSEL_GAP) - CAROUSEL_GAP)
		);
		const maxScroll = Math.max(0, el.scrollWidth - el.clientWidth);
		const next = Math.max(0, Math.min(maxScroll, el.scrollLeft + dir * step));
		el.scrollTo({ left: next, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
	}

	$effect(() => {
		const el = carouselEl;
		if (!el) {
			canScrollCarousel = false;
			canScrollLeft = false;
			canScrollRight = false;
			return;
		}

		let targetScrollLeft = el.scrollLeft;
		let rafId: number | null = null;

		const cancelRaf = () => {
			if (rafId !== null) {
				cancelAnimationFrame(rafId);
				rafId = null;
			}
		};

		const animateScroll = () => {
			const diff = targetScrollLeft - el.scrollLeft;
			if (Math.abs(diff) < 0.5) {
				el.scrollLeft = targetScrollLeft;
				rafId = null;
				updateCarouselScrollState(el);
				return;
			}
			const prev = el.scrollLeft;
			el.scrollLeft = prev + diff * 0.22;
			if (Math.abs(el.scrollLeft - prev) < 0.05) {
				el.scrollLeft = targetScrollLeft;
				rafId = null;
				updateCarouselScrollState(el);
				return;
			}
			updateCarouselScrollState(el);
			rafId = requestAnimationFrame(animateScroll);
		};

		const handleWheel = (e: WheelEvent) => {
			const maxScroll = el.scrollWidth - el.clientWidth;
			if (maxScroll <= 1) return;

			if (Math.abs(e.deltaY) > 0 && Math.abs(e.deltaY) >= Math.abs(e.deltaX)) {
				e.preventDefault();
				const normalizedDelta =
					e.deltaMode === 1
						? e.deltaY * 32
						: e.deltaMode === 2
							? e.deltaY * el.clientWidth
							: e.deltaY * 1.15;

				if (rafId === null) {
					targetScrollLeft = el.scrollLeft;
				}
				targetScrollLeft = Math.max(0, Math.min(maxScroll, targetScrollLeft + normalizedDelta));

				if (prefersReducedMotion()) {
					cancelRaf();
					el.scrollLeft = targetScrollLeft;
					updateCarouselScrollState(el);
					return;
				}

				if (rafId === null) {
					rafId = requestAnimationFrame(animateScroll);
				}
			} else if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
				// Let native horizontal trackpad deltaX scroll cleanly without fighting any lerp
				cancelRaf();
				targetScrollLeft = el.scrollLeft;
			}
		};

		const handleScroll = () => {
			updateCarouselScrollState(el);
			if (rafId === null) {
				targetScrollLeft = el.scrollLeft;
			}
		};

		measureCarousel(el);

		const ro = new ResizeObserver(() => measureCarousel(el));
		ro.observe(el);
		el.addEventListener('wheel', handleWheel, { passive: false });
		el.addEventListener('scroll', handleScroll, { passive: true });

		return () => {
			cancelRaf();
			ro.disconnect();
			el.removeEventListener('wheel', handleWheel);
			el.removeEventListener('scroll', handleScroll);
		};
	});

	$effect(() => {
		const el = carouselEl;
		void recentlyPlayedGames.length;
		if (!el) return;
		const raf = requestAnimationFrame(() => updateCarouselScrollState(el));
		return () => cancelAnimationFrame(raf);
	});

	function isTauriRuntime(): boolean {
		return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
	}

	onMount(() => {
		if (!isTauriRuntime()) return;
		let cancelled = false;

		void (async () => {
			try {
				const cached = await invoke<Record<string, HltbData>>('get_cached_hltb_data');
				if (cancelled) return;
				if (cached && typeof cached === 'object') {
					hltbMap = cached;
				}
			} catch {
				// Ignore HLTB cache load failures cleanly
			}
		})();

		return () => {
			cancelled = true;
		};
	});

	let gameStatsMap = $derived.by(() => {
		const map = new SvelteMap<string, HomeGameStats>();
		for (const g of $games) {
			const achs = g.achievements ?? [];
			const progress = computeGameProgress(achs, g.achievement_groups);
			let lastUnlockedTs = 0;
			let hasAnyUnlock = false;
			for (const a of achs) {
				if (a.unlocked || a.unlocked_time) hasAnyUnlock = true;
				const t = a.unlocked_time ?? 0;
				if (t > lastUnlockedTs) lastUnlockedTs = t;
			}
			const unlockedDisplay = progress.totalBase > 0 ? progress.unlockedBase : progress.unlockedAll;
			const totalDisplay =
				progress.totalBase > 0
					? progress.totalBase
					: progress.totalAll || g.achievements_total || 0;
			map.set(g.id, {
				completionPct: getGameCompletionPct(g),
				isPlatinum: progress.isPlatinum,
				unlockedDisplay,
				totalDisplay,
				lastUnlockedTs,
				hasAnyUnlock
			});
		}
		return map;
	});

	let runningMatchedGame = $derived.by((): Game | null => {
		const rg = $runningGame;
		if (!rg) return null;
		if (rg.game_id) {
			const byId = $games.find((g) => g.id === rg.game_id);
			if (byId) return byId;
		}
		if (rg.app_id) {
			const bySteam = $games.find((g) => g.steam_id === rg.app_id);
			if (bySteam) return bySteam;
		}
		return null;
	});

	let recentlyPlayedGames = $derived.by((): Game[] => {
		const played = [...$games]
			.filter((g) => gameStatsMap.get(g.id)?.hasAnyUnlock)
			.sort((a, b) => {
				const tsA = gameStatsMap.get(a.id)?.lastUnlockedTs ?? 0;
				const tsB = gameStatsMap.get(b.id)?.lastUnlockedTs ?? 0;
				if (tsB !== tsA) return tsB - tsA;
				return (a.name || '').localeCompare(b.name || '');
			});

		const baseList = played.length > 0 ? played : [...$games];
		if (runningMatchedGame) {
			const withoutRunning = baseList.filter((g) => g.id !== runningMatchedGame.id);
			return [runningMatchedGame, ...withoutRunning].slice(0, 16);
		}
		return baseList.slice(0, 16);
	});

	let defaultFeaturedGame = $derived.by((): Game | null => {
		if (runningMatchedGame) return runningMatchedGame;
		let best: Game | null = null;
		let bestTs = 0;
		for (const g of $games) {
			const ts = gameStatsMap.get(g.id)?.lastUnlockedTs ?? 0;
			if (ts > bestTs) {
				bestTs = ts;
				best = g;
			}
		}
		return best ?? $games[0] ?? null;
	});

	let featuredGame = $derived.by((): Game | null => {
		if (featuredGameId) {
			const selected = $games.find((g) => g.id === featuredGameId);
			if (selected) return selected;
		}
		return defaultFeaturedGame;
	});

	let isFeaturedRunning = $derived(
		Boolean(featuredGame && runningMatchedGame && featuredGame.id === runningMatchedGame.id)
	);

	$effect(() => {
		const game = featuredGame;
		if (!game || !isTauriRuntime()) return;
		const id = game.id;
		const name = game.name;
		const alreadyHandled = untrack(() => Boolean(hltbMap[id]) || Boolean(attemptedHltbIds[id]));
		if (alreadyHandled) return;

		attemptedHltbIds[id] = true;
		let cancelled = false;

		void (async () => {
			try {
				const fetched = await invoke<HltbData>('get_hltb_data', {
					gameId: id,
					gameName: name,
					forceRefresh: false
				});
				if (cancelled) return;
				if (fetched) {
					hltbMap = { ...hltbMap, [id]: fetched };
				}
			} catch {
				// Ignore individual HLTB lookup failures cleanly
			}
		})();

		return () => {
			cancelled = true;
		};
	});

	let featuredMetaParts = $derived.by((): string[] => {
		if (!featuredGame) return [];
		const stats = gameStatsMap.get(featuredGame.id);
		const parts: string[] = [getGamePlatformLabel(featuredGame)];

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

		if (!stats?.isPlatinum) {
			const remainingHours = computeRemainingCompletionistHours(
				hltbMap[featuredGame.id]?.completionist_hours,
				featuredGame.playtime_seconds ?? 0
			);
			if (remainingHours !== null) {
				parts.push(
					$i18n.t('objectives.remainingTimeBadge', {
						time: formatRemainingTimeHours(remainingHours)
					})
				);
			}
		}

		return parts;
	});

	let recentActivity = $derived.by((): RecentAchievementItem[] => {
		return $games
			.flatMap((g) => {
				const fallbackIcon = getGameHeaderUrl(g);
				return (g.achievements ?? [])
					.filter((a) => a.unlocked && a.unlocked_time)
					.map((ach) => ({
						ach,
						gameId: g.id,
						gameName: g.name || g.id,
						fallbackIcon
					}));
			})
			.sort((a, b) => (b.ach.unlocked_time ?? 0) - (a.ach.unlocked_time ?? 0))
			.slice(0, 7);
	});

	let rarityCounts = $derived.by(() => {
		const counts: Record<RarityTier7, number> = {
			mythic: 0,
			legendary: 0,
			epic: 0,
			'very-rare': 0,
			rare: 0,
			uncommon: 0,
			common: 0
		};

		for (const g of $games) {
			const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
			for (const section of progress.sections) {
				for (const ach of section.achievements) {
					if (ach.unlocked) {
						counts[getRarityTier7(ach.completionpercentage)] += 1;
					}
				}
			}
		}

		return counts;
	});

	let highRarityPct = $derived.by(() => {
		if ($totalUnlockedAchievements === 0) return 0;
		const highRarity =
			rarityCounts.mythic + rarityCounts.legendary + rarityCounts.epic + rarityCounts['very-rare'];
		return Math.round((highRarity / $totalUnlockedAchievements) * 100);
	});

	let displayName = $derived(
		$steamUser?.personaname || $settings.raUsername || $i18n.t('settings.unknownPlayer')
	);
	let avatarInitials = $derived(getUserInitials(displayName));

	function openGame(gameId: string) {
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function openAchievement(gameId: string, achievementKey: string) {
		achievementJumpIntent.set({
			gameId,
			achievementKey,
			token: Date.now()
		});
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	async function launchOrOpenGame(game: Game) {
		const isSteam =
			typeof game.source === 'object' &&
			game.source?.type === 'Emulator' &&
			game.source.value === 'Steam';
		const target =
			isSteam && game.steam_id
				? `steam://rungameid/${game.steam_id}`
				: game.path_buf?.trim() || (game.steam_id ? `steam://rungameid/${game.steam_id}` : '');

		if (isTauriRuntime() && target) {
			try {
				await open(target);
				return;
			} catch (err) {
				console.error('Failed to launch game:', err);
			}
		}
		openGame(game.id);
	}
</script>

<main class="home-page">
	<HeroBanner game={featuredGame} metaParts={featuredMetaParts} isRunning={isFeaturedRunning}>
		{#snippet actions()}
			{#if featuredGame}
				<button type="button" class="hero-cta-primary" onclick={() => openGame(featuredGame.id)}>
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
					class:is-favorited={featuredGame.is_favorite}
					aria-pressed={featuredGame.is_favorite}
					aria-label={$i18n.t(
						featuredGame.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
					)}
					title={$i18n.t(
						featuredGame.is_favorite ? 'games.action.removeFavorite' : 'games.action.addFavorite'
					)}
					onclick={() => void toggleGameFavorite(featuredGame.id)}
				>
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill={featuredGame.is_favorite ? 'currentColor' : 'none'}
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
					aria-label={$i18n.t('hero.launch')}
					title={$i18n.t('hero.launch')}
					onclick={() => void launchOrOpenGame(featuredGame)}
				>
					<svg width="15" height="15" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
						<polygon points="6 4 20 12 6 20 6 4" />
					</svg>
				</button>
			{/if}
		{/snippet}

		{#snippet empty()}
			<div class="empty-hero">
				<h1 class="empty-hero-title">Accolade</h1>
				<p class="empty-hero-desc">{$i18n.t('home.noGamesYet')}</p>
				<div class="empty-hero-actions">
					<button type="button" class="hero-cta-primary" onclick={() => settingsOpen.set(true)}>
						<span>{$i18n.t('nav.settings')}</span>
					</button>
				</div>
			</div>
		{/snippet}
	</HeroBanner>

	<div class="home-body">
		{#if recentlyPlayedGames.length > 0}
			<section class="carousel-section" aria-label={$i18n.t('home.recentlyPlayed')}>
				<div class="section-header">
					<h2 class="section-title">{$i18n.t('home.recentlyPlayed')}</h2>
					<div class="section-header-actions">
						{#if canScrollCarousel}
							<div class="carousel-nav">
								<button
									type="button"
									class="carousel-nav-btn"
									disabled={!canScrollLeft}
									aria-label={$i18n.t('stats.previous')}
									title={$i18n.t('stats.previous')}
									onclick={() => scrollCarouselByPage(-1)}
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
								<button
									type="button"
									class="carousel-nav-btn"
									disabled={!canScrollRight}
									aria-label={$i18n.t('stats.next')}
									title={$i18n.t('stats.next')}
									onclick={() => scrollCarouselByPage(1)}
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
							</div>
						{/if}
						<button
							type="button"
							class="section-link"
							onclick={() => void goto(resolve('/(app)/games'))}
						>
							<span>{$i18n.t('topbar.library')}</span>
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
								<path d="M9 18l6-6-6-6" />
							</svg>
						</button>
					</div>
				</div>

				<div
					class="carousel-track"
					bind:this={carouselEl}
					style:--carousel-card-width="{carouselCardWidth}px"
				>
					{#each recentlyPlayedGames as game (game.id)}
						{@const stats = gameStatsMap.get(game.id)}
						<CoverCard
							{game}
							pct={stats?.completionPct ?? 0}
							isPlatinum={stats?.isPlatinum ?? false}
							selected={featuredGame?.id === game.id}
							showMeta={false}
							size="carousel"
							onclick={() => (featuredGameId = game.id)}
							ondblclick={() => openGame(game.id)}
						/>
					{/each}
				</div>
			</section>
		{/if}

		<section class="bento-grid">
			<BentoCard title={$i18n.t('main.recentActivity')} padding="md">
				{#if recentActivity.length > 0}
					<div class="activity-list">
						{#each recentActivity as item (`${item.gameId}:${item.ach.key}`)}
							<AchievementRow
								ach={item.ach}
								variant="compact"
								subtitle={item.gameName}
								fallbackIcon={item.fallbackIcon}
								onclick={() => openAchievement(item.gameId, item.ach.key)}
							/>
						{/each}
					</div>
				{:else}
					<div class="empty-card-hint">{$i18n.t('main.noRecentActivity')}</div>
				{/if}
			</BentoCard>

			<BentoCard title={$i18n.t('home.profileAndRarity')} padding="md">
				{#snippet headerRight()}
					<span class="rarity-header-pill tabular-nums">
						<strong>{highRarityPct}%</strong>
						<span>{$i18n.t('statsPanel.rareShare')}</span>
					</span>
				{/snippet}

				<div class="profile-summary">
					<div class="profile-head">
						<div class="profile-avatar">
							{#if $steamUser?.avatarfull}
								<img src={$steamUser.avatarfull} alt={displayName} />
							{:else}
								<span>{avatarInitials}</span>
							{/if}
						</div>

						<div class="profile-identity">
							<div class="profile-name-row">
								<span class="profile-name">{displayName}</span>
								<span class="lvl-badge tabular-nums">LVL {$profileRank.level}</span>
							</div>
							<div class="xp-track" aria-hidden="true">
								<div class="xp-fill" style:width="{$profileRank.progressPct}%"></div>
							</div>
							<div class="xp-meta tabular-nums">
								<span>
									{$profileRank.currentLevelXp.toLocaleString($i18n.locale)} / {$profileRank.nextLevelXp.toLocaleString(
										$i18n.locale
									)} XP
								</span>
								<span>{$profileRank.progressPct}%</span>
							</div>
						</div>
					</div>

					<div class="profile-metrics">
						<div class="metric-cell">
							<span class="metric-val is-gold tabular-nums">
								{$totalCompletedGames.toLocaleString($i18n.locale)}
							</span>
							<span class="metric-label">{$i18n.t('main.platinums')}</span>
						</div>
						<div class="metric-cell">
							<span class="metric-val tabular-nums">
								{$profileRank.score.toLocaleString($i18n.locale)} G
							</span>
							<span class="metric-label">{$i18n.t('main.gamerscore')}</span>
						</div>
						<div class="metric-cell">
							<span class="metric-val tabular-nums">
								{$totalUnlockedAchievements.toLocaleString($i18n.locale)}
							</span>
							<span class="metric-label">{$i18n.t('progression.byAchievements')}</span>
						</div>
					</div>
				</div>

				<div class="rarity-divider" aria-hidden="true"></div>

				<ul class="rarity-list">
					{#each RARITY_TIERS_7 as tier, idx (tier)}
						{@const count = rarityCounts[tier]}
						{@const rawPct =
							$totalUnlockedAchievements > 0 ? (count / $totalUnlockedAchievements) * 100 : 0}
						{@const barWidth = count > 0 ? Math.max(rawPct, 2) : 0}
						<li class="rarity-row">
							<span class="rarity-dot" style:background={getRarityCssVar(tier)} aria-hidden="true"
							></span>
							<span class="rarity-label">{rarityLabelByIndex($i18n.language, idx)}</span>
							<div class="rarity-track" aria-hidden="true">
								<div class="rarity-fill" style:width="{barWidth}%"></div>
							</div>
							<span class="rarity-count tabular-nums">{count.toLocaleString($i18n.locale)}</span>
						</li>
					{/each}
				</ul>
			</BentoCard>
		</section>
	</div>
</main>

<style>
	.home-page {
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

	/* ── Main Content Body ── */
	.home-body {
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: 6px var(--page-gutter) 48px;
		display: flex;
		flex-direction: column;
		gap: 28px;
	}

	/* ── Recently Played Carousel ── */
	.carousel-section {
		display: flex;
		flex-direction: column;
		gap: 12px;
		min-width: 0;
	}

	.section-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}

	.section-header-actions {
		display: inline-flex;
		align-items: center;
		gap: 8px;
	}

	.carousel-nav {
		display: inline-flex;
		align-items: center;
		gap: 4px;
	}

	.carousel-nav-btn {
		width: 26px;
		height: 26px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			opacity var(--dur-fast) var(--ease-out);
	}

	.carousel-nav-btn:hover:not(:disabled) {
		color: var(--text-primary);
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	.carousel-nav-btn:disabled {
		opacity: 0.32;
		cursor: default;
	}

	.section-title {
		font-size: 15px;
		font-weight: 600;
		letter-spacing: -0.01em;
		color: var(--text-primary);
		margin: 0;
	}

	.section-link {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 4px 10px;
		border-radius: var(--radius-pill);
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 12.5px;
		font-weight: 500;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out);
	}

	.section-link svg {
		transition: transform var(--dur-fast) var(--ease-out);
	}

	.section-link:hover {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.section-link:hover svg {
		transform: translateX(2px);
	}

	.carousel-track {
		display: flex;
		align-items: flex-start;
		gap: 16px;
		overflow-x: auto;
		overflow-y: hidden;
		padding: 10px 8px 18px;
		margin: -10px -8px -10px;
		scrollbar-width: none;
		-ms-overflow-style: none;
	}

	.carousel-track::-webkit-scrollbar {
		display: none;
	}

	/* ── Airy 2-Column Bento Grid ── */
	.bento-grid {
		display: grid;
		grid-template-columns: minmax(0, 1.12fr) minmax(0, 1fr);
		gap: 20px;
		align-items: stretch;
	}

	.activity-list {
		display: flex;
		flex-direction: column;
		gap: 2px;
		margin: 0 -8px;
	}

	.empty-card-hint {
		flex: 1;
		display: flex;
		align-items: center;
		justify-content: center;
		min-height: 160px;
		font-size: 13px;
		color: var(--text-muted);
	}

	/* ── Profile & Rarity Card ── */
	.rarity-header-pill {
		display: inline-flex;
		align-items: baseline;
		gap: 5px;
		font-size: 11.5px;
		color: var(--text-muted);
	}

	.rarity-header-pill strong {
		font-weight: 700;
		color: var(--text-primary);
	}

	.profile-summary {
		display: flex;
		flex-direction: column;
		gap: 16px;
	}

	.profile-head {
		display: flex;
		align-items: center;
		gap: 14px;
	}

	.profile-avatar {
		width: 44px;
		height: 44px;
		border-radius: 50%;
		overflow: hidden;
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		font-weight: 700;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.profile-avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.profile-identity {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.profile-name-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.profile-name {
		font-size: 15px;
		font-weight: 700;
		letter-spacing: -0.01em;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.lvl-badge {
		font-size: 10.5px;
		font-weight: 700;
		letter-spacing: 0.02em;
		padding: 3px 8px;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
		color: var(--active-text);
		flex-shrink: 0;
	}

	.xp-track {
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.xp-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.xp-meta {
		display: flex;
		justify-content: space-between;
		gap: 8px;
		font-size: 11px;
		color: var(--text-muted);
	}

	.profile-metrics {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 12px;
		padding: 12px 14px;
		border-radius: var(--radius-md);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
	}

	.metric-cell {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.metric-val {
		font-size: 16px;
		font-weight: 700;
		letter-spacing: -0.02em;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.metric-val.is-gold {
		color: var(--gold-bright);
	}

	.metric-label {
		font-size: 11px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.rarity-divider {
		height: 1px;
		background: var(--border-subtle);
		margin: 16px 0 14px;
	}

	.rarity-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.rarity-row {
		display: grid;
		grid-template-columns: 6px 94px minmax(0, 1fr) auto;
		align-items: center;
		gap: 10px;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
	}

	.rarity-label {
		font-size: 12.5px;
		color: var(--text-secondary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.rarity-track {
		height: 5px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.rarity-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.rarity-count {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
		min-width: 32px;
		text-align: right;
	}

	@media (prefers-reduced-motion: reduce) {
		.hero-cta-primary,
		.hero-cta-primary svg,
		.hero-icon-btn,
		.carousel-nav-btn,
		.section-link,
		.section-link svg,
		.xp-fill,
		.rarity-fill {
			transition: none;
		}

		.hero-cta-primary:hover,
		.hero-cta-primary:hover svg,
		.hero-cta-primary:active,
		.hero-icon-btn:hover,
		.section-link:hover svg {
			transform: none;
		}
	}

	@media (max-width: 960px) {
		.bento-grid {
			grid-template-columns: 1fr;
		}
	}
</style>
