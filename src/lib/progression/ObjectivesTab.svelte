<script lang="ts">
	// src/lib/progression/ObjectivesTab.svelte
	import { onDestroy, onMount, tick } from 'svelte';
	import { get } from 'svelte/store';
	import { invoke } from '@tauri-apps/api/core';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		games,
		computeGameProgress,
		computeRemainingCompletionistHours,
		formatRemainingTimeHours,
		getGameIconUrl,
		getRarityCssVar,
		getRarityTier7,
		getRarityTierIndex,
		type Achievement,
		type Game,
		type HltbData
	} from '$lib/stores/Games.js';
	import { i18n, rarityLabelByIndex } from '$lib/stores/i18n.js';
	import { achievementJumpIntent, searchQuery, settingsOpen } from '$lib/stores/ui.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';

	type SortMode = 'progression' | 'remaining' | 'remaining_time';
	type RouletteMode = 'all' | 'game' | 'achievement';

	type RouletteGameCandidate = {
		id: string;
		kind: 'game';
		game: Game;
		unlockedCount: number;
		totalCount: number;
		pct: number;
		remainingHours: number | null;
	};

	type RouletteAchievementCandidate = {
		id: string;
		kind: 'achievement';
		game: Game;
		achievement: Achievement;
		reasonType: 'progress' | 'accessible' | 'game';
		reasonPct: number;
		progressCurrent: number | null;
		progressMax: number | null;
		unlockedCount: number;
		totalCount: number;
		gamePct: number;
		completionPct: number;
	};

	type RouletteCandidate = RouletteGameCandidate | RouletteAchievementCandidate;

	const SPIN_STEP_DELAYS_MS = [55, 62, 70, 79, 89, 101, 114, 129, 146, 165, 186, 208];

	let sortBy = $state<SortMode>('progression');
	let hltbMap = $state<Record<string, HltbData>>({});

	let rouletteOpen = $state(false);
	let rouletteMode = $state<RouletteMode>('all');
	let isSpinning = $state(false);
	let spinJustLanded = $state(false);
	let displayedCandidate = $state<RouletteCandidate | null>(null);
	let selectedCandidate = $state<RouletteCandidate | null>(null);
	let failedCandidateId = $state<string | null>(null);

	let triggerBtnEl = $state<HTMLButtonElement | null>(null);
	let modalEl = $state<HTMLDivElement | null>(null);
	let lastPickedId: string | null = null;
	let spinTimerId: ReturnType<typeof setTimeout> | null = null;
	let spinGeneration = 0;

	let sortPills = $derived<FilterPillItem[]>([
		{ id: 'progression', label: $i18n.t('objectives.sort.progression') },
		{ id: 'remaining', label: $i18n.t('objectives.sort.remaining') },
		{ id: 'remaining_time', label: $i18n.t('objectives.sort.remainingTime') }
	]);

	let rouletteModePills = $derived<FilterPillItem[]>([
		{ id: 'all', label: $i18n.t('objectives.roulette.modeAll') },
		{ id: 'game', label: $i18n.t('objectives.roulette.modeGame') },
		{ id: 'achievement', label: $i18n.t('objectives.roulette.modeAchievement') }
	]);

	onMount(() => {
		let cancelled = false;

		void (async () => {
			let initialMap: Record<string, HltbData> = {};
			try {
				const cached = await invoke<Record<string, HltbData>>('get_cached_hltb_data');
				if (cancelled) return;
				if (cached && typeof cached === 'object') {
					initialMap = cached;
					hltbMap = cached;
				}
			} catch {
				// Ignore cache load failure (e.g. non-Tauri preview)
			}

			const missingCandidates = get(games)
				.map((g) => {
					const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
					return {
						game: g,
						totalCount: progress.totalBase,
						isPlatinum: progress.isPlatinum,
						progression: progress.platinumPct
					};
				})
				.filter((item) => item.totalCount > 0 && !item.isPlatinum && !initialMap[item.game.id])
				.sort((a, b) => b.progression - a.progression)
				.slice(0, 25);

			for (const item of missingCandidates) {
				if (cancelled) return;
				try {
					const fetched = await invoke<HltbData>('get_hltb_data', {
						gameId: item.game.id,
						gameName: item.game.name,
						forceRefresh: false
					});
					if (cancelled) return;
					if (fetched) {
						hltbMap = { ...hltbMap, [item.game.id]: fetched };
					}
				} catch {
					// Skip individual HLTB lookup errors cleanly
				}
			}
		})();

		return () => {
			cancelled = true;
		};
	});

	let incompleteGames = $derived.by(() =>
		$games
			.map((g) => {
				const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
				const remaining = progress.totalBase - progress.unlockedBase;
				const remainingHours = computeRemainingCompletionistHours(
					hltbMap[g.id]?.completionist_hours,
					g.playtime_seconds ?? 0
				);
				return {
					...g,
					unlockedCount: progress.unlockedBase,
					totalCount: progress.totalBase,
					remainingCount: remaining,
					progression: progress.platinumPct,
					isPlatinum: progress.isPlatinum,
					remainingHours
				};
			})
			.filter((g) => g.totalCount > 0 && !g.isPlatinum)
	);

	let sortedGames = $derived.by(() => {
		const mapped = [...incompleteGames];
		if (sortBy === 'progression') {
			return mapped.sort((a, b) => b.progression - a.progression);
		}
		if (sortBy === 'remaining_time') {
			return mapped.sort((a, b) => {
				if (a.remainingHours !== null && b.remainingHours !== null) {
					return a.remainingHours - b.remainingHours || a.remainingCount - b.remainingCount;
				}
				if (a.remainingHours !== null) return -1;
				if (b.remainingHours !== null) return 1;
				return b.progression - a.progression;
			});
		}
		return mapped.sort((a, b) => a.remainingCount - b.remainingCount);
	});

	let fastestGames = $derived.by(() =>
		incompleteGames
			.filter((g): g is typeof g & { remainingHours: number } => g.remainingHours !== null)
			.sort((a, b) => a.remainingHours - b.remainingHours || a.remainingCount - b.remainingCount)
			.slice(0, 6)
	);

	let easyAchievements = $derived.by(() => {
		const locked = $games.flatMap((g) => {
			const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
			return progress.sections
				.filter((s) => !s.archived)
				.flatMap((s) =>
					s.achievements
						.filter((a) => !a.unlocked && !a.archived)
						.map((a) => ({ ...a, gameId: g.id, gameName: g.name }))
				);
		});
		return locked
			.sort(
				(a, b) =>
					(parseFloat(b.completionpercentage) || 0) - (parseFloat(a.completionpercentage) || 0)
			)
			.slice(0, 10);
	});

	function getGameIcon(game: Game): string {
		const url = getGameIconUrl(game);
		if (url) return url;
		if (game.steam_id) {
			return `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`;
		}
		return '';
	}

	let roulettePools = $derived.by(() => {
		const startedGames: RouletteGameCandidate[] = [];
		const unstartedGames: RouletteGameCandidate[] = [];
		const primaryAchievements: RouletteAchievementCandidate[] = [];
		const startedFallbackAchievements: RouletteAchievementCandidate[] = [];
		const bestPerIncompleteGame = Object.create(null) as Record<
			string,
			RouletteAchievementCandidate
		>;
		const seenAchievementIds = Object.create(null) as Record<string, true>;

		for (const game of $games) {
			const progress = computeGameProgress(game.achievements ?? [], game.achievement_groups);
			if (progress.totalBase <= 0 || progress.isPlatinum) continue;

			const isStarted = progress.unlockedBase > 0;
			const remainingHours = computeRemainingCompletionistHours(
				hltbMap[game.id]?.completionist_hours,
				game.playtime_seconds ?? 0
			);
			const gameCandidate: RouletteGameCandidate = {
				id: `game:${game.id}`,
				kind: 'game',
				game,
				unlockedCount: progress.unlockedBase,
				totalCount: progress.totalBase,
				pct: progress.platinumPct,
				remainingHours
			};

			if (isStarted) {
				startedGames.push(gameCandidate);
			} else {
				unstartedGames.push(gameCandidate);
			}

			for (const section of progress.sections) {
				if (section.archived) continue;
				for (const ach of section.achievements) {
					if (ach.unlocked || ach.archived) continue;
					const candidateId = `ach:${game.id}:${ach.key}`;
					if (seenAchievementIds[candidateId]) continue;
					seenAchievementIds[candidateId] = true;

					const maxProg = ach.max_progress;
					const hasTracked = typeof maxProg === 'number' && Number.isFinite(maxProg) && maxProg > 0;
					const rawCurProg =
						typeof ach.progress === 'number' && Number.isFinite(ach.progress) ? ach.progress : 0;
					const ratio = hasTracked ? rawCurProg / maxProg : 0;
					const meetsProgress = hasTracked && ratio >= 0.5;

					const parsedCompletion = parseFloat(ach.completionpercentage);
					const completionPct = Number.isFinite(parsedCompletion) ? parsedCompletion : 0;
					const meetsAccessible = isStarted && completionPct >= 25;

					const commonFields = {
						id: candidateId,
						kind: 'achievement' as const,
						game,
						achievement: ach,
						progressCurrent: hasTracked ? Math.max(0, rawCurProg) : null,
						progressMax: hasTracked ? maxProg : null,
						unlockedCount: progress.unlockedBase,
						totalCount: progress.totalBase,
						gamePct: Math.round(progress.platinumPct),
						completionPct
					};

					if (meetsProgress || meetsAccessible) {
						primaryAchievements.push({
							...commonFields,
							reasonType: meetsProgress ? 'progress' : 'accessible',
							reasonPct: meetsProgress
								? Math.min(100, Math.round(ratio * 100))
								: Number(completionPct.toFixed(1))
						});
						continue;
					}

					const fallbackCandidate: RouletteAchievementCandidate = {
						...commonFields,
						reasonType: completionPct > 0 ? 'accessible' : 'game',
						reasonPct:
							completionPct > 0
								? Number(completionPct.toFixed(1))
								: Math.round(progress.platinumPct)
					};

					if (isStarted) {
						startedFallbackAchievements.push(fallbackCandidate);
					}

					const existingBest = bestPerIncompleteGame[game.id];
					if (!existingBest || fallbackCandidate.completionPct > existingBest.completionPct) {
						bestPerIncompleteGame[game.id] = fallbackCandidate;
					}
				}
			}
		}

		const gameCandidates = startedGames.length > 0 ? startedGames : unstartedGames;

		let achievementCandidates: RouletteAchievementCandidate[];
		if (primaryAchievements.length > 0) {
			achievementCandidates = primaryAchievements;
		} else if (startedFallbackAchievements.length > 0) {
			achievementCandidates = [...startedFallbackAchievements]
				.sort((a, b) => b.completionPct - a.completionPct)
				.slice(0, 12);
		} else {
			achievementCandidates = Object.values(bestPerIncompleteGame)
				.sort((a, b) => b.completionPct - a.completionPct)
				.slice(0, 12);
		}

		return { gameCandidates, achievementCandidates };
	});

	let currentPoolCount = $derived.by(() => {
		const { gameCandidates, achievementCandidates } = roulettePools;
		if (rouletteMode === 'game') return gameCandidates.length;
		if (rouletteMode === 'achievement') return achievementCandidates.length;
		return gameCandidates.length + achievementCandidates.length;
	});

	function clearSpinTimer(): void {
		if (spinTimerId !== null) {
			clearTimeout(spinTimerId);
			spinTimerId = null;
		}
	}

	function cancelSpin(): void {
		clearSpinTimer();
		spinGeneration += 1;
		isSpinning = false;
	}

	onDestroy(() => {
		cancelSpin();
	});

	function pickRandomItem<T>(items: readonly T[]): T {
		return items[Math.floor(Math.random() * items.length)];
	}

	function pickWinner(
		mode: RouletteMode,
		gamePool: readonly RouletteGameCandidate[],
		achPool: readonly RouletteAchievementCandidate[],
		prevId: string | null
	): RouletteCandidate | null {
		if (mode === 'game') {
			if (gamePool.length === 0) return null;
			const eligible =
				gamePool.length > 1 && prevId ? gamePool.filter((c) => c.id !== prevId) : gamePool;
			return pickRandomItem(eligible.length > 0 ? eligible : gamePool);
		}

		if (mode === 'achievement') {
			if (achPool.length === 0) return null;
			const eligible =
				achPool.length > 1 && prevId ? achPool.filter((c) => c.id !== prevId) : achPool;
			return pickRandomItem(eligible.length > 0 ? eligible : achPool);
		}

		const total = gamePool.length + achPool.length;
		if (total === 0) return null;
		if (total === 1) return gamePool[0] ?? achPool[0] ?? null;

		const eligibleGames = prevId ? gamePool.filter((c) => c.id !== prevId) : gamePool;
		const eligibleAchs = prevId ? achPool.filter((c) => c.id !== prevId) : achPool;

		if (eligibleGames.length > 0 && eligibleAchs.length > 0) {
			return Math.random() < 0.5 ? pickRandomItem(eligibleGames) : pickRandomItem(eligibleAchs);
		}
		if (eligibleGames.length > 0) return pickRandomItem(eligibleGames);
		if (eligibleAchs.length > 0) return pickRandomItem(eligibleAchs);

		return pickRandomItem([...gamePool, ...achPool]);
	}

	function buildPreviewPool(
		mode: RouletteMode,
		gamePool: readonly RouletteGameCandidate[],
		achPool: readonly RouletteAchievementCandidate[]
	): RouletteCandidate[] {
		if (mode === 'game') return [...gamePool];
		if (mode === 'achievement') return [...achPool];

		const mixed: RouletteCandidate[] = [];
		const maxLen = Math.max(gamePool.length, achPool.length);
		for (let i = 0; i < maxLen; i += 1) {
			if (i < gamePool.length) mixed.push(gamePool[i]);
			if (i < achPool.length) mixed.push(achPool[i]);
		}
		return mixed;
	}

	function buildPreviewSequence(
		pool: readonly RouletteCandidate[],
		winner: RouletteCandidate,
		steps: number
	): RouletteCandidate[] {
		const sequence: RouletteCandidate[] = [];
		let prevId: string | null = null;

		for (let i = 0; i < steps; i += 1) {
			const isLastPreview = i === steps - 1;
			let choices = pool.filter((c) => c.id !== prevId && (!isLastPreview || c.id !== winner.id));
			if (choices.length === 0 && isLastPreview) {
				choices = pool.filter((c) => c.id !== winner.id);
			}
			if (choices.length === 0) {
				choices = pool.filter((c) => c.id !== prevId);
			}
			const chosen = pickRandomItem(choices.length > 0 ? choices : pool);
			sequence.push(chosen);
			prevId = chosen.id;
		}

		return sequence;
	}

	function startSpin(mode: RouletteMode = rouletteMode): void {
		clearSpinTimer();
		spinGeneration += 1;
		const currentGen = spinGeneration;

		spinJustLanded = false;
		failedCandidateId = null;

		const { gameCandidates, achievementCandidates } = roulettePools;
		const winner = pickWinner(mode, gameCandidates, achievementCandidates, lastPickedId);

		if (!winner) {
			isSpinning = false;
			displayedCandidate = null;
			selectedCandidate = null;
			return;
		}

		const prefersReducedMotion =
			typeof window !== 'undefined' &&
			window.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true;

		if (prefersReducedMotion) {
			isSpinning = false;
			displayedCandidate = winner;
			selectedCandidate = winner;
			lastPickedId = winner.id;
			spinJustLanded = true;
			return;
		}

		const previewPool = buildPreviewPool(mode, gameCandidates, achievementCandidates);
		if (previewPool.length <= 1) {
			isSpinning = true;
			selectedCandidate = null;
			displayedCandidate = winner;
			spinTimerId = setTimeout(() => {
				if (currentGen !== spinGeneration) return;
				spinTimerId = null;
				displayedCandidate = winner;
				selectedCandidate = winner;
				lastPickedId = winner.id;
				isSpinning = false;
				spinJustLanded = true;
			}, 260);
			return;
		}

		const previews = buildPreviewSequence(previewPool, winner, SPIN_STEP_DELAYS_MS.length);
		isSpinning = true;
		selectedCandidate = null;
		displayedCandidate = previews[0];

		const scheduleStep = (stepIndex: number): void => {
			const delayMs = SPIN_STEP_DELAYS_MS[stepIndex];
			spinTimerId = setTimeout(() => {
				if (currentGen !== spinGeneration) return;
				const nextIndex = stepIndex + 1;
				if (nextIndex < SPIN_STEP_DELAYS_MS.length) {
					failedCandidateId = null;
					displayedCandidate = previews[nextIndex];
					scheduleStep(nextIndex);
					return;
				}
				spinTimerId = null;
				failedCandidateId = null;
				displayedCandidate = winner;
				selectedCandidate = winner;
				lastPickedId = winner.id;
				isSpinning = false;
				spinJustLanded = true;
			}, delayMs);
		};

		scheduleStep(0);
	}

	function openRoulette(): void {
		rouletteOpen = true;
		startSpin(rouletteMode);
		void tick().then(() => {
			if (rouletteOpen) modalEl?.focus();
		});
	}

	function closeRoulette(): void {
		cancelSpin();
		rouletteOpen = false;
		spinJustLanded = false;
		void tick().then(() => {
			triggerBtnEl?.focus();
		});
	}

	function switchRouletteMode(mode: RouletteMode): void {
		if (rouletteMode === mode) return;
		rouletteMode = mode;
		startSpin(mode);
	}

	function openGame(gameId: string): void {
		searchQuery.set('');
		achievementJumpIntent.set(null);
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function openAchievement(gameId: string, achievementKey: string): void {
		searchQuery.set('');
		selectedGameId.set(gameId);
		achievementJumpIntent.set({
			gameId,
			achievementKey,
			token: Date.now()
		});
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function openRouletteTarget(candidate: RouletteCandidate): void {
		cancelSpin();
		rouletteOpen = false;
		spinJustLanded = false;
		if (candidate.kind === 'game') {
			openGame(candidate.game.id);
			return;
		}
		openAchievement(candidate.game.id, candidate.achievement.key);
	}

	function formatProgressVal(n: number): string {
		return Number.isInteger(n) ? String(n) : n.toFixed(1);
	}

	function getCandidateArt(candidate: RouletteCandidate): string {
		if (candidate.kind === 'game') {
			return getGameIcon(candidate.game);
		}
		return (
			candidate.achievement.icon || candidate.achievement.icon_gray || getGameIcon(candidate.game)
		);
	}

	function handleCandidateArtError(event: Event, candidate: RouletteCandidate): void {
		const target = event.currentTarget as HTMLImageElement;
		const step = Number(target.dataset.fallbackStep ?? '0');

		if (candidate.kind === 'game') {
			if (step < 1 && candidate.game.steam_id && !target.src.includes('header.jpg')) {
				target.dataset.fallbackStep = '1';
				target.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${candidate.game.steam_id}/header.jpg`;
				return;
			}
			failedCandidateId = candidate.id;
			return;
		}

		if (
			step < 1 &&
			candidate.achievement.icon_gray &&
			target.src !== candidate.achievement.icon_gray
		) {
			target.dataset.fallbackStep = '1';
			target.src = candidate.achievement.icon_gray;
			return;
		}

		if (step < 2) {
			const gameArt = getGameIcon(candidate.game);
			if (gameArt && target.src !== gameArt) {
				target.dataset.fallbackStep = '2';
				target.src = gameArt;
				return;
			}
		}

		failedCandidateId = candidate.id;
	}

	function handleWindowKeydown(event: KeyboardEvent): void {
		if (event.key === 'Escape' && rouletteOpen && !$settingsOpen) {
			event.preventDefault();
			closeRoulette();
		}
	}

	function handleSortChange(id: string): void {
		if (id === 'progression' || id === 'remaining' || id === 'remaining_time') {
			sortBy = id;
		}
	}

	function handleRouletteModeChange(id: string): void {
		if (id === 'all' || id === 'game' || id === 'achievement') {
			switchRouletteMode(id);
		}
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="objectives-tab">
	<div class="action-bar">
		<button type="button" class="roulette-cta" bind:this={triggerBtnEl} onclick={openRoulette}>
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
				<rect width="12" height="12" x="2" y="10" rx="2" ry="2" />
				<path d="m17.92 14 3.5-3.5a2.24 2.24 0 0 0 0-3l-5-4.92a2.24 2.24 0 0 0-3 0L10 6" />
				<path d="M6 18h.01" />
				<path d="M10 14h.01" />
				<path d="M15 6h.01" />
				<path d="M18 9h.01" />
			</svg>
			<span>{$i18n.t('objectives.roulette.button')}</span>
		</button>

		<div class="sort-controls">
			<FilterPills
				items={sortPills}
				activeId={sortBy}
				onchange={handleSortChange}
				size="sm"
				ariaLabel={$i18n.t('objectives.title')}
			/>
		</div>
	</div>

	{#if fastestGames.length > 0}
		<BentoCard
			title={$i18n.t('objectives.fastestSection')}
			subtitle={$i18n.t('objectives.fastestSubtitle')}
		>
			<div class="fastest-grid">
				{#each fastestGames as game (game.id)}
					<button type="button" class="fastest-item" onclick={() => openGame(game.id)}>
						<img
							src={getGameIcon(game)}
							alt={game.name}
							class="fastest-icon"
							loading="lazy"
							decoding="async"
							onerror={(e) => {
								const t = e.currentTarget as HTMLImageElement;
								if (game.steam_id && !t.src.includes('header.jpg')) {
									t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`;
								}
							}}
						/>
						<div class="fastest-info">
							<span class="fastest-name">{game.name}</span>
							<div class="fastest-meta">
								<span class="hltb-pill tabular-nums">
									~{formatRemainingTimeHours(game.remainingHours)}
								</span>
								<span class="fastest-pct tabular-nums">{game.progression.toFixed(0)}%</span>
							</div>
						</div>
					</button>
				{/each}
			</div>
		</BentoCard>
	{/if}

	<BentoCard title={$i18n.t('objectives.title')} subtitle={$i18n.t('objectives.subtitle')}>
		{#snippet headerRight()}
			<span class="count-pill tabular-nums">{sortedGames.length}</span>
		{/snippet}

		{#if sortedGames.length > 0}
			{#key sortBy}
				<div class="games-list">
					{#each sortedGames as game (game.id)}
						<button type="button" class="game-row" onclick={() => openGame(game.id)}>
							<img
								src={getGameIcon(game)}
								alt={game.name}
								class="game-icon"
								loading="lazy"
								decoding="async"
								onerror={(e) => {
									const t = e.currentTarget as HTMLImageElement;
									if (game.steam_id && !t.src.includes('header.jpg')) {
										t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`;
									}
								}}
							/>

							<div class="game-main">
								<div class="game-head">
									<span class="game-name">{game.name}</span>
									{#if game.remainingHours !== null}
										<span
											class="hltb-tag tabular-nums"
											title={$i18n.t('objectives.remainingTimeBadge', {
												time: formatRemainingTimeHours(game.remainingHours)
											})}
										>
											~{formatRemainingTimeHours(game.remainingHours)}
										</span>
									{/if}
								</div>
								<div class="progress-track">
									<div
										class="progress-fill"
										style:width="{Math.min(100, Math.max(0, game.progression))}%"
									></div>
								</div>
							</div>

							<div class="game-metrics tabular-nums">
								<span class="game-pct">{game.progression.toFixed(1)}%</span>
								<span class="game-fraction">{game.unlockedCount}/{game.totalCount}</span>
							</div>

							<svg
								class="row-chevron"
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
								<path d="m9 18 6-6-6-6" />
							</svg>
						</button>
					{/each}
				</div>
			{/key}
		{:else}
			<p class="empty-copy">{$i18n.t('objectives.roulette.noCandidates')}</p>
		{/if}
	</BentoCard>

	{#if easyAchievements.length > 0}
		<BentoCard
			title={$i18n.t('progression.easiestTitle')}
			subtitle={$i18n.t('objectives.easySubtitle')}
		>
			<div class="easy-grid">
				{#each easyAchievements as ach (`${ach.gameId}:${ach.key}`)}
					{@const pctVal = parseFloat((ach.completionpercentage || '').replace(',', '.'))}
					{@const hasPct = Boolean(ach.completionpercentage) && Number.isFinite(pctVal)}
					{@const rarityTier = getRarityTier7(ach.completionpercentage)}
					{@const rarityColor = getRarityCssVar(rarityTier)}
					{@const rarityLabel = rarityLabelByIndex($i18n.language, getRarityTierIndex(rarityTier))}
					<button
						type="button"
						class="easy-row"
						onclick={() => openAchievement(ach.gameId, ach.key)}
					>
						<div
							class="easy-icon-wrap"
							class:has-rarity-glow={hasPct}
							data-rarity={hasPct ? rarityTier : undefined}
							style:--rarity-color={hasPct ? rarityColor : undefined}
						>
							{#if ach.icon_gray || ach.icon}
								<img
									src={ach.icon_gray || ach.icon}
									alt={ach.name || ach.key}
									class="easy-icon"
									loading="lazy"
									decoding="async"
									onerror={(e) => {
										const t = e.currentTarget as HTMLImageElement;
										t.style.display = 'none';
									}}
								/>
							{:else}
								<svg
									width="16"
									height="16"
									viewBox="0 0 24 24"
									fill="none"
									stroke="currentColor"
									stroke-width="1.8"
									aria-hidden="true"
								>
									<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
									<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
									<path d="M4 22h16" />
									<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
								</svg>
							{/if}
						</div>

						<div class="easy-info">
							<span class="easy-name">{ach.name || ach.key}</span>
							<span class="easy-game">{ach.gameName}</span>
						</div>

						{#if hasPct}
							<span class="rarity-metric tabular-nums" title={rarityLabel}>
								<span class="rarity-dot" style:background={rarityColor} aria-hidden="true"></span>
								<span>{pctVal.toFixed(1)}%</span>
							</span>
						{/if}
					</button>
				{/each}
			</div>
		</BentoCard>
	{/if}
</div>

{#if rouletteOpen}
	<div class="roulette-overlay">
		<button
			type="button"
			class="roulette-backdrop"
			aria-label={$i18n.t('objectives.roulette.close')}
			onclick={closeRoulette}
		></button>
		<div
			class="roulette-modal"
			role="dialog"
			aria-modal="true"
			aria-labelledby="roulette-modal-title"
			tabindex="-1"
			bind:this={modalEl}
		>
			<header class="roulette-header">
				<div class="roulette-header-copy">
					<h2 id="roulette-modal-title">{$i18n.t('objectives.roulette.title')}</h2>
					<p class="roulette-subtitle">{$i18n.t('objectives.roulette.subtitle')}</p>
				</div>
				<button
					type="button"
					class="roulette-close-btn"
					aria-label={$i18n.t('objectives.roulette.close')}
					onclick={closeRoulette}
				>
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path d="M18 6 6 18" />
						<path d="m6 6 12 12" />
					</svg>
				</button>
			</header>

			<div class="roulette-modes">
				<FilterPills
					items={rouletteModePills}
					activeId={rouletteMode}
					onchange={handleRouletteModeChange}
					size="sm"
					ariaLabel={$i18n.t('objectives.roulette.title')}
				/>
			</div>

			<p class="sr-only" aria-live="polite">
				{#if isSpinning}
					{$i18n.t('objectives.roulette.spinning')}
				{:else if selectedCandidate}
					{selectedCandidate.kind === 'game'
						? selectedCandidate.game.name
						: `${selectedCandidate.achievement.name} — ${selectedCandidate.game.name}`}
				{:else}
					{$i18n.t('objectives.roulette.noCandidates')}
				{/if}
			</p>

			<div
				class="roulette-stage"
				class:is-spinning={isSpinning}
				class:is-landed={!isSpinning && spinJustLanded && selectedCandidate !== null}
			>
				{#if displayedCandidate}
					{@const candidate = displayedCandidate}
					{@const artUrl = getCandidateArt(candidate)}
					<div class="roulette-stage-top">
						<span class="roulette-status-pill" class:spinning={isSpinning}>
							{#if isSpinning}
								<span class="spin-dot" aria-hidden="true"></span>
								{$i18n.t('objectives.roulette.spinning')}
							{:else if candidate.kind === 'game'}
								{$i18n.t('objectives.roulette.typeGame')}
							{:else}
								{$i18n.t('objectives.roulette.typeAchievement')}
							{/if}
						</span>
						{#if candidate.kind === 'game' && candidate.remainingHours !== null}
							<span class="hltb-pill tabular-nums">
								{$i18n.t('objectives.remainingTimeBadge', {
									time: formatRemainingTimeHours(candidate.remainingHours)
								})}
							</span>
						{:else if candidate.kind === 'achievement'}
							<span class="roulette-game-chip">
								{candidate.game.name}
							</span>
						{/if}
					</div>

					<div class="roulette-card" class:tick-cycling={isSpinning}>
						<div
							class="roulette-art-frame"
							class:achievement-art={candidate.kind === 'achievement'}
						>
							{#key candidate.id}
								{#if artUrl && failedCandidateId !== candidate.id}
									<img
										src={artUrl}
										alt={candidate.kind === 'game'
											? candidate.game.name
											: candidate.achievement.name}
										decoding="async"
										data-fallback-step="0"
										onerror={(event) => handleCandidateArtError(event, candidate)}
									/>
								{:else}
									<div class="roulette-art-fallback" aria-hidden="true">
										<svg
											width="24"
											height="24"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="1.8"
											stroke-linecap="round"
											stroke-linejoin="round"
										>
											{#if candidate.kind === 'game'}
												<line x1="6" x2="10" y1="11" y2="11" />
												<line x1="8" x2="8" y1="9" y2="13" />
												<line x1="15" x2="15.01" y1="12" y2="12" />
												<line x1="18" x2="18.01" y1="10" y2="10" />
												<path
													d="M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z"
												/>
											{:else}
												<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
												<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
												<path d="M4 22h16" />
												<path d="M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22" />
												<path d="M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22" />
												<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
											{/if}
										</svg>
									</div>
								{/if}
							{/key}
						</div>

						<div class="roulette-card-body">
							<h3 class="roulette-target-title">
								{candidate.kind === 'game' ? candidate.game.name : candidate.achievement.name}
							</h3>
							{#if candidate.kind === 'achievement' && candidate.achievement.desc}
								<p class="roulette-target-desc">{candidate.achievement.desc}</p>
							{/if}

							<div class="roulette-meta-row">
								<span class="roulette-reason-badge tabular-nums">
									{#if candidate.kind === 'game'}
										{$i18n.t('objectives.roulette.reasonGameStarted', {
											unlocked: candidate.unlockedCount,
											total: candidate.totalCount,
											pct: Math.round(candidate.pct)
										})}
									{:else if candidate.reasonType === 'progress'}
										{$i18n.t('objectives.roulette.reasonProgress', {
											pct: candidate.reasonPct
										})}
									{:else if candidate.reasonType === 'accessible'}
										{$i18n.t('objectives.roulette.reasonAccessible', {
											pct: candidate.reasonPct
										})}
									{:else}
										{$i18n.t('objectives.roulette.reasonGameStarted', {
											unlocked: candidate.unlockedCount,
											total: candidate.totalCount,
											pct: candidate.gamePct
										})}
									{/if}
								</span>

								{#if candidate.kind === 'achievement' && candidate.progressMax !== null && candidate.progressCurrent !== null}
									<span class="roulette-progress-counter tabular-nums">
										{formatProgressVal(candidate.progressCurrent)} / {formatProgressVal(
											candidate.progressMax
										)}
									</span>
								{/if}
							</div>

							{#if candidate.kind === 'game'}
								<div class="progress-track">
									<div
										class="progress-fill"
										style:width="{Math.min(100, Math.max(0, candidate.pct))}%"
									></div>
								</div>
							{:else if candidate.progressMax !== null && candidate.progressCurrent !== null}
								<div class="progress-track">
									<div
										class="progress-fill"
										style:width="{Math.min(
											100,
											Math.max(0, (candidate.progressCurrent / candidate.progressMax) * 100)
										)}%"
									></div>
								</div>
							{/if}
						</div>
					</div>
				{:else}
					<div class="roulette-empty">
						<svg
							width="26"
							height="26"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.8"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<circle cx="12" cy="12" r="10" />
							<path d="M8 12h8" />
						</svg>
						<p>{$i18n.t('objectives.roulette.noCandidates')}</p>
					</div>
				{/if}
			</div>

			<footer class="roulette-actions">
				<button
					type="button"
					class="roulette-btn-secondary"
					disabled={currentPoolCount === 0}
					onclick={() => startSpin(rouletteMode)}
				>
					<svg
						width="15"
						height="15"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						class:spinning-icon={isSpinning}
						aria-hidden="true"
					>
						<path d="M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8" />
						<path d="M3 3v5h5" />
						<path d="M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16" />
						<path d="M16 16h5v5" />
					</svg>
					<span>{$i18n.t('objectives.roulette.respin')}</span>
				</button>

				<button
					type="button"
					class="roulette-btn-primary"
					disabled={isSpinning || !selectedCandidate}
					onclick={() => {
						if (selectedCandidate) openRouletteTarget(selectedCandidate);
					}}
				>
					<span>{$i18n.t('objectives.roulette.openTarget')}</span>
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
						<path d="M5 12h14" />
						<path d="m12 5 7 7-7 7" />
					</svg>
				</button>
			</footer>
		</div>
	</div>
{/if}

<style>
	.objectives-tab {
		display: flex;
		flex-direction: column;
		gap: 20px;
		width: 100%;
		min-width: 0;
	}

	.action-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		flex-wrap: wrap;
	}

	.roulette-cta {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 38px;
		padding: 0 18px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13px;
		font-weight: 600;
		letter-spacing: -0.01em;
		cursor: pointer;
		transition:
			opacity 0.16s var(--ease-out),
			transform 0.14s var(--ease-out);
	}

	.roulette-cta:hover {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.sort-controls {
		display: flex;
		align-items: center;
		max-width: 100%;
	}

	.count-pill {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		min-width: 24px;
		height: 22px;
		padding: 0 8px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 600;
	}

	/* ── Fastest Platinums Strip ── */
	.fastest-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
		gap: 10px;
	}

	.fastest-item {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 10px 12px;
		border-radius: var(--radius-md);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		text-align: left;
		color: inherit;
		cursor: pointer;
		min-width: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.fastest-item:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: translateY(-2px);
	}

	.fastest-icon {
		width: 36px;
		height: 36px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		flex-shrink: 0;
		background: var(--bg-surface-elevated);
	}

	.fastest-info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.fastest-name {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.fastest-meta {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.fastest-pct {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.hltb-pill,
	.hltb-tag {
		display: inline-flex;
		align-items: center;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11px;
		font-weight: 600;
		white-space: nowrap;
		flex-shrink: 0;
	}

	/* ── Horizontal Game Objectives List ── */
	.games-list {
		display: flex;
		flex-direction: column;
		gap: 4px;
		animation: listIn 200ms var(--ease-out);
	}

	.game-row {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 10px 10px;
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		text-align: left;
		color: inherit;
		cursor: pointer;
		min-width: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.game-row:hover {
		background: var(--surface-hover);
		border-color: var(--border-subtle);
		transform: translateX(2px);
	}

	.game-icon {
		width: 36px;
		height: 36px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		flex-shrink: 0;
		background: var(--bg-surface-elevated);
	}

	.game-main {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 7px;
	}

	.game-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		min-width: 0;
	}

	.game-name {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.progress-track {
		width: 100%;
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width 0.35s var(--ease-out);
	}

	.game-metrics {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 2px;
		flex-shrink: 0;
		min-width: 60px;
	}

	.game-pct {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.game-fraction {
		font-size: 11px;
		color: var(--text-muted);
	}

	.row-chevron {
		color: var(--text-muted);
		flex-shrink: 0;
		opacity: 0.55;
		transition:
			transform 0.16s var(--ease-out),
			opacity 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.game-row:hover .row-chevron {
		opacity: 1;
		color: var(--text-primary);
		transform: translateX(2px);
	}

	/* ── Easiest Remaining Achievements (2-column Grid) ── */
	.easy-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 8px;
	}

	.easy-row {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 10px 12px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		text-align: left;
		color: inherit;
		cursor: pointer;
		min-width: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.easy-row:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.easy-icon-wrap {
		width: 38px;
		height: 38px;
		border-radius: var(--radius-sm);
		overflow: hidden;
		background: var(--bg-surface-elevated);
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		transition:
			transform 0.18s var(--ease-out),
			border-color 0.18s var(--ease-out),
			box-shadow 0.18s var(--ease-out);
	}

	/* Muted locked rarity glow (~45% strength since these achievements are still locked) */
	.easy-icon-wrap.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 24%, transparent);
		box-shadow:
			0 0 8px color-mix(in srgb, var(--rarity-color) 16%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 11%, transparent);
	}

	.easy-icon-wrap.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 14%, transparent);
		box-shadow: 0 0 6px color-mix(in srgb, var(--rarity-color) 9%, transparent);
	}

	.easy-icon-wrap.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 32%, transparent);
		box-shadow:
			0 0 11px color-mix(in srgb, var(--rarity-color) 22%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 15%, transparent);
	}

	.easy-row:hover .easy-icon-wrap.has-rarity-glow {
		transform: scale(1.04);
		border-color: color-mix(in srgb, var(--rarity-color) 36%, transparent);
		box-shadow:
			0 0 11px color-mix(in srgb, var(--rarity-color) 24%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.easy-row:hover .easy-icon-wrap.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 22%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 14%, transparent);
	}

	.easy-row:hover
		.easy-icon-wrap.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 46%, transparent);
		box-shadow:
			0 0 14px color-mix(in srgb, var(--rarity-color) 30%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 20%, transparent);
	}

	.easy-icon {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.easy-info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.easy-name {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.easy-game {
		font-size: 11.5px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.rarity-metric {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.empty-copy {
		font-size: 13px;
		color: var(--text-muted);
		margin: 4px 0;
	}

	/* ── Backlog Roulette Modal (Kuro Monochrome) ── */
	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		padding: 0;
		margin: -1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
		white-space: nowrap;
		border: 0;
	}

	.roulette-overlay {
		position: fixed;
		inset: 0;
		z-index: 950;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		background: rgba(0, 0, 0, 0.72);
		backdrop-filter: blur(14px);
		-webkit-backdrop-filter: blur(14px);
		animation: rouletteFadeIn 0.18s var(--ease-out) both;
	}

	.roulette-backdrop {
		position: absolute;
		inset: 0;
		border: 0;
		padding: 0;
		margin: 0;
		background: transparent;
		cursor: default;
	}

	.roulette-modal {
		position: relative;
		z-index: 1;
		width: min(540px, 100%);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-modal);
		padding: 24px;
		display: flex;
		flex-direction: column;
		gap: 18px;
		outline: none;
		animation: rouletteSpringIn 0.24s var(--ease-spring) both;
	}

	.roulette-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
	}

	.roulette-header-copy {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.roulette-header h2 {
		margin: 0;
		font-size: 18px;
		font-weight: 700;
		letter-spacing: -0.02em;
		color: var(--text-primary);
	}

	.roulette-subtitle {
		margin: 0;
		font-size: 12.5px;
		color: var(--text-muted);
		line-height: 1.45;
	}

	.roulette-close-btn {
		width: 32px;
		height: 32px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out);
	}

	.roulette-close-btn:hover {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	.roulette-modes {
		display: flex;
		justify-content: flex-start;
	}

	.roulette-stage {
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: 16px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		min-height: 158px;
		transition:
			border-color 0.2s var(--ease-out),
			background 0.2s var(--ease-out);
	}

	.roulette-stage.is-spinning {
		border-color: var(--border-hover);
	}

	.roulette-stage.is-landed {
		border-color: var(--accent-border);
		animation: rouletteLandFlash 0.45s var(--ease-out);
	}

	.roulette-stage-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: wrap;
	}

	.roulette-status-pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 3px 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}

	.roulette-status-pill.spinning {
		color: var(--text-primary);
	}

	.spin-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
		animation: spinPulse 0.7s ease-in-out infinite;
	}

	.roulette-game-chip {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		max-width: 240px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.roulette-card {
		display: flex;
		align-items: center;
		gap: 14px;
		min-width: 0;
	}

	.roulette-card.tick-cycling {
		animation: rouletteTick 0.14s var(--ease-out);
	}

	.roulette-art-frame {
		width: 72px;
		height: 72px;
		border-radius: var(--radius-md);
		overflow: hidden;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.roulette-art-frame.achievement-art {
		width: 64px;
		height: 64px;
	}

	.roulette-art-frame img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.roulette-art-fallback {
		width: 100%;
		height: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}

	.roulette-card-body {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.roulette-target-title {
		margin: 0;
		font-size: 16px;
		font-weight: 700;
		letter-spacing: -0.015em;
		color: var(--text-primary);
		overflow: hidden;
		text-overflow: ellipsis;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
	}

	.roulette-target-desc {
		margin: 0;
		font-size: 12.5px;
		color: var(--text-secondary);
		line-height: 1.4;
		overflow: hidden;
		text-overflow: ellipsis;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
	}

	.roulette-meta-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		flex-wrap: wrap;
	}

	.roulette-reason-badge {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
	}

	.roulette-progress-counter {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.roulette-empty {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 20px 12px;
		color: var(--text-muted);
		text-align: center;
	}

	.roulette-empty p {
		margin: 0;
		font-size: 13px;
	}

	.roulette-actions {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 10px;
	}

	.roulette-btn-secondary,
	.roulette-btn-primary {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		height: 38px;
		padding: 0 18px;
		border-radius: var(--radius-pill);
		font-size: 13px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			opacity 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.roulette-btn-secondary {
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
	}

	.roulette-btn-secondary:hover:not(:disabled) {
		border-color: var(--border-hover);
		background: var(--surface-3);
		transform: translateY(-1px);
	}

	.roulette-btn-primary {
		background: var(--active-bg);
		border: none;
		color: var(--active-text);
	}

	.roulette-btn-primary:hover:not(:disabled) {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.roulette-btn-secondary:disabled,
	.roulette-btn-primary:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}

	.spinning-icon {
		animation: spinRotate 0.7s linear infinite;
	}

	@keyframes listIn {
		from {
			opacity: 0;
			transform: translateY(5px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@keyframes rouletteFadeIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes rouletteSpringIn {
		from {
			opacity: 0;
			transform: scale(0.96) translateY(8px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}

	@keyframes rouletteTick {
		from {
			opacity: 0.65;
			transform: translateY(-2px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@keyframes rouletteLandFlash {
		0% {
			background: var(--bg-surface-elevated);
		}
		100% {
			background: var(--bg-base);
		}
	}

	@keyframes spinPulse {
		0%,
		100% {
			opacity: 0.35;
		}
		50% {
			opacity: 1;
		}
	}

	@keyframes spinRotate {
		from {
			transform: rotate(0deg);
		}
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.games-list,
		.roulette-overlay,
		.roulette-modal,
		.roulette-stage.is-landed,
		.roulette-card.tick-cycling,
		.spin-dot,
		.spinning-icon {
			animation: none;
		}
	}

	@media (max-width: 768px) {
		.easy-grid {
			grid-template-columns: 1fr;
		}

		.roulette-card {
			flex-direction: column;
			align-items: flex-start;
		}

		.roulette-actions {
			flex-direction: column-reverse;
			align-items: stretch;
		}
	}
</style>
