<script module lang="ts">
	const weekdayFmtCache: Record<string, Intl.DateTimeFormat> = {};
	const fullDateFmtCache: Record<string, Intl.DateTimeFormat> = {};
	const timeFmtCache: Record<string, Intl.DateTimeFormat> = {};

	function getWeekdayFmt(locale: string): Intl.DateTimeFormat {
		const key = locale || 'default';
		let fmt = weekdayFmtCache[key];
		if (!fmt) {
			fmt = new Intl.DateTimeFormat(locale || undefined, { weekday: 'short' });
			weekdayFmtCache[key] = fmt;
		}
		return fmt;
	}

	function getFullDateFmt(locale: string): Intl.DateTimeFormat {
		const key = locale || 'default';
		let fmt = fullDateFmtCache[key];
		if (!fmt) {
			fmt = new Intl.DateTimeFormat(locale || undefined, {
				weekday: 'long',
				day: 'numeric',
				month: 'long',
				year: 'numeric'
			});
			fullDateFmtCache[key] = fmt;
		}
		return fmt;
	}

	function getTimeFmt(locale: string): Intl.DateTimeFormat {
		const key = locale || 'default';
		let fmt = timeFmtCache[key];
		if (!fmt) {
			fmt = new Intl.DateTimeFormat(locale || undefined, {
				hour: '2-digit',
				minute: '2-digit'
			});
			timeFmtCache[key] = fmt;
		}
		return fmt;
	}

	function dayKeyFromSec(sec: number): string {
		const d = new Date(sec * 1000);
		if (Number.isNaN(d.getTime())) return '1970-01-01';
		const y = d.getFullYear();
		const m = String(d.getMonth() + 1).padStart(2, '0');
		const day = String(d.getDate()).padStart(2, '0');
		return `${y}-${m}-${day}`;
	}
</script>

<script lang="ts">
	// src/lib/progression/JournalTab.svelte
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		games,
		librarySummary,
		getGameIconUrl,
		getRarityCssVar,
		getRarityTier7,
		getRarityTierIndex,
		type Achievement,
		type Game
	} from '$lib/stores/Games.js';
	import {
		pinnedAchievementsCache,
		ensureAllPinned,
		togglePinnedCached,
		initPinnedListener,
		playSessionsCache,
		ensurePlaySessions,
		initPlaySessionsListener,
		type PlaySession
	} from '$lib/stores/dataCache.js';
	import { toLocalDateKey } from '$lib/utils/progressionMetrics.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import { achievementJumpIntent } from '$lib/stores/ui.js';
	import { i18n, rarityLabelByIndex } from '$lib/stores/i18n.js';
	import BentoCard from '$lib/components/BentoCard.svelte';

	type PinnedItem = {
		game: Game;
		achievement: Achievement;
	};

	type AchievementEvent = {
		type: 'achievement';
		timestampSec: number;
		achievement: Achievement;
		game: Game;
	};

	type CompletionEvent = {
		type: 'completion';
		timestampSec: number;
		game: Game;
	};

	type SessionEvent = {
		type: 'session';
		timestampSec: number;
		session: PlaySession;
		game: Game | null;
		gameName: string;
		unlockedAchievements: Achievement[];
		unlockedCount: number;
	};

	type JournalEvent = AchievementEvent | CompletionEvent | SessionEvent;

	type ResolvedPlaySession = {
		session: PlaySession;
		game: Game | null;
		gameName: string;
		unlockedAchievements: Achievement[];
		unlockedCount: number;
	};

	type ChartDay = {
		key: string;
		weekday: string;
		fullDate: string;
		durationSeconds: number;
		heightPx: number;
		isToday: boolean;
	};

	type EventGroup = {
		dateKey: string;
		firstTimestampSec: number;
		dateLabel: string;
		achievementCount: number;
		sessionSeconds: number;
		events: JournalEvent[];
	};

	let selectedFilter = $state('all');
	let pinnedMap = $derived($pinnedAchievementsCache);
	let playSessions = $derived($playSessionsCache.items);

	async function unpinAchievement(gameId: string, achKey: string, event: MouseEvent) {
		event.stopPropagation();
		try {
			await togglePinnedCached(gameId, achKey);
		} catch (e) {
			console.error(e);
		}
	}

	function openGame(gameId: string) {
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function jumpToAchievement(gameId: string, ach: Achievement) {
		achievementJumpIntent.set({
			gameId,
			achievementKey: ach.key,
			token: Date.now()
		});
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function formatProgressVal(v: number): string {
		return Number.isInteger(v) ? String(v) : v.toFixed(1);
	}

	function formatSessionDuration(seconds: number): string {
		const total = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
		if (total === 0) return '0m';
		if (total < 60) return `${total}s`;
		if (total < 3600) {
			return `${Math.floor(total / 60)}m`;
		}
		const hours = Math.floor(total / 3600);
		const mins = Math.floor((total % 3600) / 60);
		return `${hours}h${String(mins).padStart(2, '0')}`;
	}

	function resolveSessionGame(session: PlaySession): Game | null {
		if (session.game_id) {
			const byId = $librarySummary.byId.get(session.game_id);
			if (byId) return byId;
		}
		if (session.appid > 0) {
			const bySteam = $librarySummary.bySteamId.get(session.appid);
			if (bySteam) return bySteam;
		}
		return null;
	}

	function resolveSessionUnlockedAchievements(
		session: PlaySession,
		game: Game | null
	): Achievement[] {
		const rawUnlocked = session.unlocked_achievements ?? [];
		if (!game || rawUnlocked.length === 0) return [];
		const keySet = new SvelteSet(rawUnlocked.map((k) => k.trim().toLowerCase()).filter(Boolean));
		if (keySet.size === 0) return [];
		return (game.achievements ?? []).filter((a) => {
			const key = a.key?.trim().toLowerCase() ?? '';
			const name = a.name?.trim().toLowerCase() ?? '';
			return (key.length > 0 && keySet.has(key)) || (name.length > 0 && keySet.has(name));
		});
	}

	function getSessionGameName(session: PlaySession, game: Game | null): string {
		if (game?.name?.trim()) return game.name;
		if (session.game_id?.trim()) return session.game_id;
		if (session.appid > 0) return `AppID ${session.appid}`;
		return 'Unknown';
	}

	function getGameIcon(game: Game): string {
		const url = getGameIconUrl(game);
		if (url) return url;
		if (game.steam_id) {
			return `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`;
		}
		return '';
	}

	function getSessionGameIcon(session: PlaySession, game: Game | null): string {
		if (game) {
			const icon = getGameIcon(game);
			if (icon) return icon;
		}
		if (session.appid > 0) {
			return `https://cdn.cloudflare.steamstatic.com/steam/apps/${session.appid}/header.jpg`;
		}
		return '';
	}

	function getEventKey(event: JournalEvent): string {
		switch (event.type) {
			case 'achievement':
				return `ach:${event.game.id}:${event.achievement.key}`;
			case 'completion':
				return `completion:${event.game.id}`;
			case 'session':
				return `session:${event.session.started_at}:${event.session.appid}:${event.session.game_id}`;
		}
	}

	function formatTime(timestampSec: number): string {
		if (!timestampSec || !Number.isFinite(timestampSec)) return '';
		return getTimeFmt($i18n.locale).format(timestampSec * 1000);
	}

	function parseRarityPct(raw?: string | null): number | null {
		if (!raw) return null;
		const parsed = parseFloat(raw.replace(',', '.'));
		return Number.isFinite(parsed) ? parsed : null;
	}

	onMount(() => {
		initPinnedListener();
		initPlaySessionsListener();
		void ensureAllPinned();
		void ensurePlaySessions();
	});

	let pinnedAchievements = $derived.by((): PinnedItem[] => {
		const list: PinnedItem[] = [];
		for (const g of $games) {
			if (selectedFilter !== 'all' && g.id !== selectedFilter) continue;
			const keys = pinnedMap[g.id];
			if (!keys || keys.length === 0) continue;
			const wantedSet = new SvelteSet(keys.map((k) => k.trim().toLowerCase()));
			for (const a of g.achievements ?? []) {
				if (wantedSet.has(a.key.trim().toLowerCase())) {
					list.push({ game: g, achievement: a });
				}
			}
		}
		return list;
	});

	let resolvedSessions = $derived.by((): ResolvedPlaySession[] => {
		return playSessions.map((session) => {
			const game = resolveSessionGame(session);
			const unlockedAchievements = resolveSessionUnlockedAchievements(session, game);
			const rawCount = session.unlocked_achievements?.length ?? 0;
			return {
				session,
				game,
				gameName: getSessionGameName(session, game),
				unlockedAchievements,
				unlockedCount: rawCount > 0 ? rawCount : unlockedAchievements.length
			};
		});
	});

	let filteredSessions = $derived.by((): ResolvedPlaySession[] => {
		if (selectedFilter === 'all') return resolvedSessions;
		return resolvedSessions.filter(
			(item) => item.game?.id === selectedFilter || item.session.game_id === selectedFilter
		);
	});

	let chart7d = $derived.by(() => {
		const nowMs = Date.now();
		const now = new Date(nowMs);
		const todayKey = dayKeyFromSec(Math.floor(nowMs / 1000));
		const totalsByDay: Record<string, number> = {};

		for (const { session } of filteredSessions) {
			if (!Number.isFinite(session.started_at) || session.started_at <= 0) continue;
			const key = dayKeyFromSec(session.started_at);
			totalsByDay[key] = (totalsByDay[key] ?? 0) + Math.max(0, session.duration_seconds || 0);
		}

		const weekdayFmt = getWeekdayFmt($i18n.locale);
		const fullDateFmt = getFullDateFmt($i18n.locale);

		const rawDays: Omit<ChartDay, 'heightPx'>[] = [];
		for (let offset = 6; offset >= 0; offset--) {
			const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - offset);
			const key = toLocalDateKey(d);
			rawDays.push({
				key,
				weekday: weekdayFmt.format(d),
				fullDate: fullDateFmt.format(d),
				durationSeconds: totalsByDay[key] ?? 0,
				isToday: key === todayKey
			});
		}

		const totalSeconds = rawDays.reduce((acc, day) => acc + day.durationSeconds, 0);
		const maxSeconds = Math.max(1, ...rawDays.map((day) => day.durationSeconds));

		const days: ChartDay[] = rawDays.map((day) => ({
			...day,
			heightPx:
				day.durationSeconds > 0
					? Math.max(8, Math.round((day.durationSeconds / maxSeconds) * 92))
					: 0
		}));

		return {
			days,
			totalSeconds
		};
	});

	let allEvents = $derived.by((): JournalEvent[] => {
		const events: JournalEvent[] = [];

		for (const g of $games) {
			if (selectedFilter !== 'all' && g.id !== selectedFilter) continue;

			const achs = g.achievements ?? [];
			let unlockedCount = 0;
			let lastUnlockedTime = 0;
			for (let i = 0; i < achs.length; i += 1) {
				const a = achs[i];
				if (!a.unlocked) continue;
				const ts = a.unlocked_time ?? 0;
				unlockedCount += 1;
				if (ts > lastUnlockedTime) lastUnlockedTime = ts;
				events.push({
					type: 'achievement',
					timestampSec: ts,
					achievement: a,
					game: g
				});
			}

			const total = g.achievements_total || achs.length || 0;
			if (total > 0 && unlockedCount === total) {
				events.push({
					type: 'completion',
					timestampSec: lastUnlockedTime,
					game: g
				});
			}
		}

		for (const item of filteredSessions) {
			const endTimestamp =
				item.session.started_at + Math.max(0, item.session.duration_seconds || 0);
			events.push({
				type: 'session',
				timestampSec: endTimestamp,
				session: item.session,
				game: item.game,
				gameName: item.gameName,
				unlockedAchievements: item.unlockedAchievements,
				unlockedCount: item.unlockedCount
			});
		}

		return events.sort((a, b) => b.timestampSec - a.timestampSec);
	});

	const EVENT_BATCH_SIZE = 60;
	let visibleEventLimit = $state(EVENT_BATCH_SIZE);

	$effect(() => {
		void selectedFilter;
		visibleEventLimit = EVENT_BATCH_SIZE;
	});

	let visibleTimeline = $derived.by((): { groups: EventGroup[]; hasMore: boolean } => {
		const groups: EventGroup[] = [];
		const dateFmt = getFullDateFmt($i18n.locale);
		let currentGroup: EventGroup | null = null;
		let renderedEvents = 0;
		let hasMore = false;

		for (let i = 0; i < allEvents.length; i += 1) {
			const e = allEvents[i];
			const dateKey = dayKeyFromSec(e.timestampSec);

			if (!currentGroup || currentGroup.dateKey !== dateKey) {
				if (renderedEvents >= visibleEventLimit) {
					hasMore = true;
					break;
				}
				currentGroup = {
					dateKey,
					firstTimestampSec: e.timestampSec,
					dateLabel: dateFmt.format(e.timestampSec * 1000).toUpperCase(),
					achievementCount: 0,
					sessionSeconds: 0,
					events: []
				};
				groups.push(currentGroup);
			}

			if (e.type === 'achievement') {
				currentGroup.achievementCount += 1;
			} else if (e.type === 'session') {
				currentGroup.sessionSeconds += Math.max(0, e.session.duration_seconds || 0);
			}

			if (renderedEvents < visibleEventLimit) {
				currentGroup.events.push(e);
				renderedEvents += 1;
			} else {
				hasMore = true;
			}
		}

		return { groups, hasMore };
	});

	let visibleGroups = $derived(visibleTimeline.groups);
	let hasMoreGroups = $derived(visibleTimeline.hasMore);

	function observeLoadMore(node: HTMLElement) {
		if (typeof IntersectionObserver === 'undefined') return;
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((entry) => entry.isIntersecting)) {
					visibleEventLimit += EVENT_BATCH_SIZE;
				}
			},
			{ rootMargin: '400px 0px' }
		);
		observer.observe(node);
		return {
			destroy() {
				observer.disconnect();
			}
		};
	}
</script>

<div class="journal-tab">
	<div class="filter-bar">
		<p class="filter-subtitle">{$i18n.t('journal.subtitle')}</p>
		<div class="select-wrap">
			<select
				bind:value={selectedFilter}
				class="game-select"
				aria-label={$i18n.t('journal.allGames')}
			>
				<option value="all">{$i18n.t('journal.allGames')}</option>
				{#each $games as game (game.id)}
					<option value={game.id}>{game.name}</option>
				{/each}
			</select>
			<svg
				class="select-chevron"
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
				<path d="m6 9 6 6 6-6" />
			</svg>
		</div>
	</div>

	<BentoCard title={$i18n.t('journal.session.chartTitle')}>
		{#snippet headerRight()}
			<span class="chart-total-pill tabular-nums">
				{$i18n.t('journal.session.chartTotal', {
					duration: formatSessionDuration(chart7d.totalSeconds)
				})}
			</span>
		{/snippet}

		<div class="chart-plot" aria-label={$i18n.t('journal.session.chartTitle')}>
			<div class="chart-gridlines" aria-hidden="true">
				<div class="chart-gridline"></div>
				<div class="chart-gridline"></div>
				<div class="chart-gridline"></div>
			</div>
			<div class="chart-bars" role="list">
				{#each chart7d.days as day (day.key)}
					{@const formattedDuration = formatSessionDuration(day.durationSeconds)}
					<div
						class="chart-col"
						class:is-today={day.isToday}
						class:has-playtime={day.durationSeconds > 0}
						role="listitem"
						title={`${day.fullDate} — ${formattedDuration}`}
					>
						<div class="chart-bar-area">
							{#if day.durationSeconds > 0}
								<span class="chart-value tabular-nums">{formattedDuration}</span>
								<div class="chart-bar-fill" style:height="{day.heightPx}px"></div>
							{:else}
								<div class="chart-bar-stub"></div>
							{/if}
						</div>
						<span class="chart-day-label tabular-nums">{day.weekday}</span>
					</div>
				{/each}
			</div>
		</div>

		{#if chart7d.totalSeconds === 0}
			<p class="chart-empty-hint">{$i18n.t('journal.session.noSessions7d')}</p>
		{/if}
	</BentoCard>

	{#if pinnedAchievements.length > 0}
		<BentoCard title={$i18n.t('journal.pinnedSection')}>
			{#snippet headerRight()}
				<span class="pill-meta tabular-nums">
					{$i18n.t('journal.pinnedCount', { count: pinnedAchievements.length })}
				</span>
			{/snippet}

			<div class="pinned-list">
				{#each pinnedAchievements as item (`${item.game.id}:pin:${item.achievement.key}`)}
					{@const ach = item.achievement}
					{@const pctVal = parseRarityPct(ach.completionpercentage)}
					{@const rarityTier = getRarityTier7(ach.completionpercentage)}
					{@const rarityColor = getRarityCssVar(rarityTier)}
					{@const rarityLabel = rarityLabelByIndex($i18n.language, getRarityTierIndex(rarityTier))}
					{@const gameIconUrl = getGameIcon(item.game)}
					<div class="pinned-row">
						<button
							type="button"
							class="pinned-main"
							title={$i18n.t('journal.openGame')}
							onclick={() => jumpToAchievement(item.game.id, ach)}
						>
							{#if gameIconUrl}
								<img
									src={gameIconUrl}
									alt={item.game.name}
									class="game-thumb"
									loading="lazy"
									decoding="async"
									onerror={(e) => {
										const t = e.currentTarget as HTMLImageElement;
										if (item.game.steam_id && !t.src.includes('header.jpg')) {
											t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${item.game.steam_id}/header.jpg`;
										} else {
											t.style.display = 'none';
										}
									}}
								/>
							{:else}
								<div class="game-thumb game-placeholder" aria-hidden="true">
									<svg
										width="16"
										height="16"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="2"
										stroke-linecap="round"
										stroke-linejoin="round"
									>
										<line x1="6" y1="12" x2="10" y2="12" />
										<line x1="8" y1="10" x2="8" y2="14" />
										<line x1="15" y1="13" x2="15.01" y2="13" />
										<line x1="18" y1="11" x2="18.01" y2="11" />
										<rect x="2" y="6" width="20" height="12" rx="4" />
									</svg>
								</div>
							{/if}

							{#if ach.icon || ach.icon_gray}
								<img
									src={ach.unlocked ? ach.icon || ach.icon_gray : ach.icon_gray || ach.icon}
									alt={ach.name || ach.key}
									class="ach-thumb"
									class:is-locked={!ach.unlocked}
									class:has-rarity-glow={pctVal !== null}
									data-rarity={pctVal !== null ? rarityTier : undefined}
									style:--rarity-color={pctVal !== null ? rarityColor : undefined}
									loading="lazy"
									decoding="async"
									onerror={(e) => {
										const t = e.currentTarget as HTMLImageElement;
										t.style.display = 'none';
									}}
								/>
							{:else}
								<div
									class="ach-thumb ach-placeholder"
									class:is-locked={!ach.unlocked}
									class:has-rarity-glow={pctVal !== null}
									data-rarity={pctVal !== null ? rarityTier : undefined}
									style:--rarity-color={pctVal !== null ? rarityColor : undefined}
									aria-hidden="true"
								>
									<svg
										width="16"
										height="16"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="1.8"
									>
										<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
										<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
										<path d="M4 22h16" />
										<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
									</svg>
								</div>
							{/if}

							<div class="row-text">
								<span class="row-title">{ach.name || ach.key}</span>
								<span class="row-subtitle">
									{item.game.name}
									{#if ach.desc}
										· <span class="pin-desc">{ach.desc}</span>
									{/if}
								</span>
								{#if !ach.unlocked && ach.max_progress && ach.max_progress > 0}
									{@const cur = ach.progress ?? 0}
									{@const pct = Math.min(Math.max((cur / ach.max_progress) * 100, 0), 100)}
									<div class="pin-progress-wrap">
										<div class="pin-progress-track">
											<div class="pin-progress-fill" style:width="{pct}%"></div>
										</div>
										<span class="pin-progress-txt tabular-nums">
											{formatProgressVal(cur)} / {formatProgressVal(ach.max_progress)}
										</span>
									</div>
								{/if}
							</div>
						</button>

						<div class="pinned-actions">
							{#if pctVal !== null}
								<span class="rarity-metric tabular-nums" title={rarityLabel}>
									<span class="rarity-dot" style:background={rarityColor} aria-hidden="true"></span>
									<span>{pctVal.toFixed(1)}%</span>
								</span>
							{/if}
							<button
								type="button"
								class="unpin-btn"
								onclick={(e) => void unpinAchievement(item.game.id, ach.key, e)}
							>
								<svg
									width="11"
									height="11"
									viewBox="0 0 24 24"
									fill="currentColor"
									stroke="currentColor"
									stroke-width="2"
									stroke-linecap="round"
									stroke-linejoin="round"
									aria-hidden="true"
								>
									<line x1="12" y1="17" x2="12" y2="22" />
									<path
										d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
									/>
								</svg>
								<span>{$i18n.t('hud.unpin')}</span>
							</button>
						</div>
					</div>
				{/each}
			</div>
		</BentoCard>
	{/if}

	{#if visibleGroups.length > 0}
		<div class="timeline">
			{#each visibleGroups as group (group.dateKey)}
				<section class="day-group">
					<header class="day-header">
						<h3 class="date-label">{group.dateLabel}</h3>
						<span class="day-summary tabular-nums">
							{#if group.achievementCount > 0 && group.sessionSeconds > 0}
								{$i18n.t('journal.countAchievements', { count: group.achievementCount })} · {formatSessionDuration(
									group.sessionSeconds
								)}
							{:else if group.achievementCount > 0}
								{$i18n.t('journal.countAchievements', { count: group.achievementCount })}
							{:else if group.sessionSeconds > 0}
								{formatSessionDuration(group.sessionSeconds)}
							{:else}
								{$i18n.t('journal.countAchievements', { count: group.events.length })}
							{/if}
						</span>
					</header>

					<div class="events-card">
						{#each group.events as event (getEventKey(event))}
							{#if event.type === 'session'}
								{@const sessionIconUrl = getSessionGameIcon(event.session, event.game)}
								<div class="event-row is-session">
									<div class="event-leading">
										{#if sessionIconUrl}
											<img
												src={sessionIconUrl}
												alt={event.gameName}
												class="game-thumb"
												loading="lazy"
												decoding="async"
												onerror={(e) => {
													const t = e.currentTarget as HTMLImageElement;
													const fallbackAppId =
														event.game?.steam_id ||
														(event.session.appid > 0 ? event.session.appid : null);
													if (fallbackAppId && !t.src.includes('header.jpg')) {
														t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${fallbackAppId}/header.jpg`;
													} else {
														t.style.display = 'none';
													}
												}}
											/>
										{:else}
											<div class="game-thumb game-placeholder" aria-hidden="true">
												<svg
													width="16"
													height="16"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="2"
													stroke-linecap="round"
													stroke-linejoin="round"
												>
													<line x1="6" y1="12" x2="10" y2="12" />
													<line x1="8" y1="10" x2="8" y2="14" />
													<line x1="15" y1="13" x2="15.01" y2="13" />
													<line x1="18" y1="11" x2="18.01" y2="11" />
													<rect x="2" y="6" width="20" height="12" rx="4" />
												</svg>
											</div>
										{/if}
									</div>

									<div class="event-body">
										<div class="session-headline">
											<span class="session-badge">{$i18n.t('journal.session.badge')}</span>
											{#if event.game}
												{@const targetGame = event.game}
												<button
													type="button"
													class="session-title-btn"
													title={$i18n.t('journal.openGame')}
													onclick={() => openGame(targetGame.id)}
												>
													{$i18n.t('journal.session.entryTitle', {
														duration: formatSessionDuration(event.session.duration_seconds),
														game: event.gameName
													})}
												</button>
											{:else}
												<span class="row-title">
													{$i18n.t('journal.session.entryTitle', {
														duration: formatSessionDuration(event.session.duration_seconds),
														game: event.gameName
													})}
												</span>
											{/if}
										</div>

										<div class="session-subline">
											{#if event.unlockedCount > 0}
												<span class="session-unlocks-pill tabular-nums">
													{$i18n.t('journal.session.unlockedCount', {
														count: event.unlockedCount
													})}
												</span>
											{:else}
												<span class="session-no-unlocks">
													{$i18n.t('journal.session.noUnlocks')}
												</span>
											{/if}
										</div>

										{#if event.unlockedAchievements.length > 0 && event.game}
											{@const targetGame = event.game}
											<div class="session-chips">
												{#each event.unlockedAchievements as ach, idx (ach.key || `${ach.name}:${idx}`)}
													{@const chipPct = parseRarityPct(ach.completionpercentage)}
													{@const chipTier = getRarityTier7(ach.completionpercentage)}
													{@const chipColor = getRarityCssVar(chipTier)}
													<button
														type="button"
														class="session-ach-chip"
														title={$i18n.t('journal.openGame')}
														onclick={() => jumpToAchievement(targetGame.id, ach)}
													>
														{#if ach.icon || ach.icon_gray}
															<img
																src={ach.icon || ach.icon_gray}
																alt={ach.name || ach.key}
																class="session-chip-icon"
																class:has-rarity-glow={chipPct !== null}
																data-rarity={chipPct !== null ? chipTier : undefined}
																style:--rarity-color={chipPct !== null ? chipColor : undefined}
																loading="lazy"
																decoding="async"
																onerror={(e) => {
																	const t = e.currentTarget as HTMLImageElement;
																	t.style.display = 'none';
																}}
															/>
														{/if}
														<span class="session-chip-name">{ach.name || ach.key}</span>
													</button>
												{/each}
											</div>
										{/if}
									</div>

									<div class="event-meta tabular-nums">
										<span class="event-time">{formatTime(event.timestampSec)}</span>
										<span class="session-duration">
											{formatSessionDuration(event.session.duration_seconds)}
										</span>
									</div>
								</div>
							{:else if event.type === 'achievement'}
								{@const pctVal = parseRarityPct(event.achievement.completionpercentage)}
								{@const rarityTier = getRarityTier7(event.achievement.completionpercentage)}
								{@const rarityColor = getRarityCssVar(rarityTier)}
								{@const rarityLabel = rarityLabelByIndex(
									$i18n.language,
									getRarityTierIndex(rarityTier)
								)}
								{@const achGameIconUrl = getGameIcon(event.game)}
								<button
									type="button"
									class="event-row is-clickable"
									title={$i18n.t('journal.openGame')}
									onclick={() => jumpToAchievement(event.game.id, event.achievement)}
								>
									<div class="event-leading">
										{#if achGameIconUrl}
											<img
												src={achGameIconUrl}
												alt={event.game.name}
												class="game-thumb"
												loading="lazy"
												decoding="async"
												onerror={(e) => {
													const t = e.currentTarget as HTMLImageElement;
													if (event.game.steam_id && !t.src.includes('header.jpg')) {
														t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${event.game.steam_id}/header.jpg`;
													} else {
														t.style.display = 'none';
													}
												}}
											/>
										{:else}
											<div class="game-thumb game-placeholder" aria-hidden="true">
												<svg
													width="16"
													height="16"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="2"
													stroke-linecap="round"
													stroke-linejoin="round"
												>
													<line x1="6" y1="12" x2="10" y2="12" />
													<line x1="8" y1="10" x2="8" y2="14" />
													<line x1="15" y1="13" x2="15.01" y2="13" />
													<line x1="18" y1="11" x2="18.01" y2="11" />
													<rect x="2" y="6" width="20" height="12" rx="4" />
												</svg>
											</div>
										{/if}
										{#if event.achievement.icon}
											<img
												src={event.achievement.icon}
												alt={event.achievement.name}
												class="ach-thumb"
												class:has-rarity-glow={pctVal !== null}
												data-rarity={pctVal !== null ? rarityTier : undefined}
												style:--rarity-color={pctVal !== null ? rarityColor : undefined}
												loading="lazy"
												decoding="async"
												onerror={(e) => {
													const t = e.currentTarget as HTMLImageElement;
													t.style.display = 'none';
												}}
											/>
										{:else}
											<div
												class="ach-thumb ach-placeholder"
												class:has-rarity-glow={pctVal !== null}
												data-rarity={pctVal !== null ? rarityTier : undefined}
												style:--rarity-color={pctVal !== null ? rarityColor : undefined}
												aria-hidden="true"
											>
												<svg
													width="16"
													height="16"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="1.8"
												>
													<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
													<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
													<path d="M4 22h16" />
													<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
												</svg>
											</div>
										{/if}
									</div>

									<div class="event-body">
										<span class="row-title">{event.achievement.name || event.achievement.key}</span>
										<span class="row-subtitle">{event.game.name}</span>
									</div>

									<div class="event-meta tabular-nums">
										<span class="event-time">{formatTime(event.timestampSec)}</span>
										{#if pctVal !== null}
											<span class="rarity-metric" title={rarityLabel}>
												<span class="rarity-dot" style:background={rarityColor} aria-hidden="true"
												></span>
												<span>{pctVal.toFixed(1)}%</span>
											</span>
										{/if}
									</div>
								</button>
							{:else}
								{@const compGameIconUrl = getGameIcon(event.game)}
								<button
									type="button"
									class="event-row is-clickable is-completion"
									title={$i18n.t('journal.openGame')}
									onclick={() => openGame(event.game.id)}
								>
									<div class="event-leading">
										{#if compGameIconUrl}
											<img
												src={compGameIconUrl}
												alt={event.game.name}
												class="game-thumb"
												loading="lazy"
												decoding="async"
												onerror={(e) => {
													const t = e.currentTarget as HTMLImageElement;
													if (event.game.steam_id && !t.src.includes('header.jpg')) {
														t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${event.game.steam_id}/header.jpg`;
													} else {
														t.style.display = 'none';
													}
												}}
											/>
										{:else}
											<div class="game-thumb game-placeholder" aria-hidden="true">
												<svg
													width="16"
													height="16"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="2"
													stroke-linecap="round"
													stroke-linejoin="round"
												>
													<line x1="6" y1="12" x2="10" y2="12" />
													<line x1="8" y1="10" x2="8" y2="14" />
													<line x1="15" y1="13" x2="15.01" y2="13" />
													<line x1="18" y1="11" x2="18.01" y2="11" />
													<rect x="2" y="6" width="20" height="12" rx="4" />
												</svg>
											</div>
										{/if}
										<div class="trophy-badge" aria-hidden="true">
											<svg
												width="17"
												height="17"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="2"
												stroke-linecap="round"
												stroke-linejoin="round"
											>
												<path
													d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55.47.98.97 1.21C11.47 18.44 12 19 12 19s.53-.56 1.03-.79c.5-.23.97-.66.97-1.21v-2.34M7 2h10a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z"
												/>
											</svg>
										</div>
									</div>

									<div class="event-body">
										<span class="row-title completion-title">{$i18n.t('journal.completed')}</span>
										<span class="row-subtitle">{event.game.name}</span>
									</div>

									<div class="event-meta tabular-nums">
										<span class="event-time">{formatTime(event.timestampSec)}</span>
										<span class="platinum-pill">100%</span>
									</div>
								</button>
							{/if}
						{/each}
					</div>
				</section>
			{/each}
		</div>
		{#if hasMoreGroups}
			<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
		{/if}
	{:else if pinnedAchievements.length === 0}
		<BentoCard>
			<p class="empty-copy">{$i18n.t('journal.empty')}</p>
		</BentoCard>
	{/if}
</div>

<style>
	.load-more-sentinel {
		width: 100%;
		height: 1px;
		pointer-events: none;
	}

	.journal-tab {
		display: flex;
		flex-direction: column;
		gap: 20px;
		width: 100%;
		min-width: 0;
	}

	.filter-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		flex-wrap: wrap;
	}

	.filter-subtitle {
		margin: 0;
		font-size: 13px;
		color: var(--text-muted);
	}

	.select-wrap {
		position: relative;
		display: inline-flex;
		align-items: center;
		min-width: min(210px, 100%);
		max-width: 100%;
	}

	.game-select {
		appearance: none;
		-webkit-appearance: none;
		width: 100%;
		height: 36px;
		padding: 0 34px 0 14px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		font-weight: 500;
		cursor: pointer;
		transition:
			border-color 0.16s var(--ease-out),
			background 0.16s var(--ease-out);
	}

	.game-select:hover {
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
	}

	.game-select option {
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.select-chevron {
		position: absolute;
		right: 12px;
		pointer-events: none;
		color: var(--text-muted);
	}

	/* ── 7-day Playtime Chart ── */
	.chart-total-pill,
	.pill-meta {
		display: inline-flex;
		align-items: center;
		padding: 4px 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 600;
	}

	.chart-plot {
		position: relative;
		padding-top: 10px;
	}

	.chart-gridlines {
		position: absolute;
		inset: 24px 0 26px;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		pointer-events: none;
	}

	.chart-gridline {
		width: 100%;
		height: 1px;
		background: rgba(255, 255, 255, 0.05);
	}

	:global([data-theme='light']) .chart-gridline {
		background: rgba(24, 24, 27, 0.07);
	}

	.chart-bars {
		position: relative;
		z-index: 1;
		display: grid;
		grid-template-columns: repeat(7, minmax(0, 1fr));
		gap: 10px;
		align-items: end;
	}

	.chart-col {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}

	.chart-bar-area {
		width: 100%;
		height: 118px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: flex-end;
		gap: 6px;
	}

	.chart-value {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.chart-col.is-today .chart-value {
		color: var(--text-primary);
	}

	.chart-bar-fill {
		width: min(44px, 78%);
		border-radius: 8px 8px 4px 4px;
		background:
			repeating-linear-gradient(
				-45deg,
				rgba(255, 255, 255, 0.22) 0 2px,
				rgba(255, 255, 255, 0.06) 2px 6px
			),
			var(--bg-surface-elevated);
		border: 1px solid rgba(255, 255, 255, 0.14);
		transition:
			height 0.28s var(--ease-out),
			transform 0.16s var(--ease-out),
			opacity 0.16s var(--ease-out);
	}

	:global([data-theme='light']) .chart-bar-fill {
		background:
			repeating-linear-gradient(
				-45deg,
				rgba(24, 24, 27, 0.18) 0 2px,
				rgba(24, 24, 27, 0.04) 2px 6px
			),
			var(--bg-surface-elevated);
		border-color: rgba(24, 24, 27, 0.16);
	}

	.chart-col.is-today .chart-bar-fill {
		background: var(--accent);
		border-color: var(--accent);
	}

	.chart-col.has-playtime:hover .chart-bar-fill {
		transform: translateY(-2px);
		filter: brightness(1.08);
	}

	.chart-bar-stub {
		width: min(44px, 78%);
		height: 3px;
		border-radius: var(--radius-pill);
		background: var(--border-subtle);
	}

	.chart-day-label {
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-muted);
		text-transform: capitalize;
	}

	.chart-col.is-today .chart-day-label {
		color: var(--text-primary);
		font-weight: 700;
	}

	.chart-empty-hint {
		margin: 12px 0 0;
		font-size: 12.5px;
		color: var(--text-muted);
		text-align: center;
	}

	/* ── Pinned Achievements ── */
	.pinned-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.pinned-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 8px 10px;
		border-radius: var(--radius-md);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.pinned-row:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.pinned-main {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 12px;
		border: none;
		background: transparent;
		padding: 0;
		text-align: left;
		color: inherit;
		cursor: pointer;
	}

	.pinned-main:active {
		transform: none;
	}

	.pinned-actions {
		display: flex;
		align-items: center;
		gap: 12px;
		flex-shrink: 0;
	}

	.pin-desc {
		color: var(--text-muted);
	}

	.pin-progress-wrap {
		display: flex;
		align-items: center;
		gap: 10px;
		margin-top: 6px;
		max-width: 320px;
	}

	.pin-progress-track {
		flex: 1;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 13%, transparent);
		overflow: hidden;
	}

	.pin-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width 0.3s var(--ease-out);
	}

	.pin-progress-txt {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.unpin-btn {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 28px;
		padding: 0 10px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.unpin-btn:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
	}

	/* ── Chronological Timeline ── */
	.timeline {
		display: flex;
		flex-direction: column;
		gap: 22px;
	}

	.day-group {
		display: flex;
		flex-direction: column;
		gap: 10px;
		animation: groupIn 200ms var(--ease-out);
	}

	.day-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		padding: 0 4px;
	}

	.date-label {
		margin: 0;
		font-size: 11.5px;
		font-weight: 700;
		letter-spacing: 0.06em;
		color: var(--text-muted);
	}

	.day-summary {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.events-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		overflow: hidden;
		display: flex;
		flex-direction: column;
	}

	.event-row {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 12px 16px;
		border: none;
		border-bottom: 1px solid var(--border-subtle);
		background: transparent;
		text-align: left;
		color: inherit;
		min-width: 0;
		transition: background 0.16s var(--ease-out);
	}

	.event-row:last-child {
		border-bottom: none;
	}

	.event-row.is-clickable {
		cursor: pointer;
	}

	.event-row.is-clickable:hover {
		background: var(--surface-hover);
	}

	.event-row.is-clickable:active {
		transform: none;
	}

	.event-row.is-session {
		align-items: flex-start;
	}

	.event-row.is-completion {
		background: color-mix(in srgb, var(--gold) 6%, transparent);
	}

	.event-row.is-completion:hover {
		background: color-mix(in srgb, var(--gold) 11%, transparent);
	}

	.event-leading {
		display: flex;
		align-items: center;
		gap: 10px;
		flex-shrink: 0;
	}

	.game-thumb {
		width: 34px;
		height: 34px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		background: var(--bg-surface-elevated);
		flex-shrink: 0;
	}

	.game-placeholder {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}

	.ach-thumb {
		width: 34px;
		height: 34px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		background: var(--bg-surface-elevated);
		flex-shrink: 0;
		transition:
			transform 0.18s var(--ease-out),
			border-color 0.18s var(--ease-out),
			box-shadow 0.18s var(--ease-out);
	}

	.ach-thumb.is-locked {
		opacity: 0.72;
	}

	/* Unlocked rarity glow (full strength, soft on common, richer on epic/legendary/mythic) */
	.ach-thumb.has-rarity-glow:not(.is-locked) {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 48%, transparent);
		box-shadow:
			0 0 11px color-mix(in srgb, var(--rarity-color) 32%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 22%, transparent);
	}

	.ach-thumb.has-rarity-glow:not(.is-locked)[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 26%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 15%, transparent);
	}

	.ach-thumb.has-rarity-glow:not(.is-locked):is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 62%, transparent);
		box-shadow:
			0 0 13px color-mix(in srgb, var(--rarity-color) 40%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 26%, transparent);
	}

	/* Locked pinned rarity glow (~45% strength) */
	.ach-thumb.is-locked.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 24%, transparent);
		box-shadow:
			0 0 8px color-mix(in srgb, var(--rarity-color) 16%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 11%, transparent);
	}

	.ach-thumb.is-locked.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 14%, transparent);
		box-shadow: 0 0 6px color-mix(in srgb, var(--rarity-color) 9%, transparent);
	}

	.ach-thumb.is-locked.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 32%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 21%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 14%, transparent);
	}

	.pinned-row:hover .ach-thumb.has-rarity-glow:not(.is-locked),
	.event-row.is-clickable:hover .ach-thumb.has-rarity-glow:not(.is-locked) {
		transform: scale(1.05);
		border-color: color-mix(in srgb, var(--rarity-color) 68%, transparent);
		box-shadow:
			0 0 14px color-mix(in srgb, var(--rarity-color) 44%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 30%, transparent);
	}

	.pinned-row:hover .ach-thumb.has-rarity-glow:not(.is-locked)[data-rarity='common'],
	.event-row.is-clickable:hover .ach-thumb.has-rarity-glow:not(.is-locked)[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 38%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 22%, transparent);
	}

	.pinned-row:hover
		.ach-thumb.has-rarity-glow:not(.is-locked):is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		),
	.event-row.is-clickable:hover
		.ach-thumb.has-rarity-glow:not(.is-locked):is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 76%, transparent);
		box-shadow:
			0 0 16px color-mix(in srgb, var(--rarity-color) 52%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 34%, transparent);
	}

	.pinned-row:hover .ach-thumb.is-locked.has-rarity-glow {
		transform: scale(1.04);
		border-color: color-mix(in srgb, var(--rarity-color) 36%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 23%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.ach-placeholder {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}

	.trophy-badge {
		width: 34px;
		height: 34px;
		border-radius: var(--radius-sm);
		background: color-mix(in srgb, var(--gold) 14%, transparent);
		border: 1px solid color-mix(in srgb, var(--gold) 32%, transparent);
		color: var(--gold);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.row-text,
	.event-body {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.row-title {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.row-subtitle {
		font-size: 12px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.completion-title {
		color: var(--gold);
	}

	.platinum-pill {
		display: inline-flex;
		align-items: center;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--gold) 14%, transparent);
		border: 1px solid color-mix(in srgb, var(--gold) 32%, transparent);
		color: var(--gold);
		font-size: 11px;
		font-weight: 700;
	}

	/* ── Session Details ── */
	.session-headline {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		min-width: 0;
	}

	.session-badge {
		display: inline-flex;
		align-items: center;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 10.5px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		flex-shrink: 0;
	}

	.session-title-btn {
		border: none;
		background: transparent;
		padding: 0;
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		text-align: left;
		cursor: pointer;
	}

	.session-title-btn:hover {
		text-decoration: underline;
		text-underline-offset: 3px;
	}

	.session-subline {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.session-unlocks-pill {
		display: inline-flex;
		align-items: center;
		padding: 1px 7px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 11px;
		font-weight: 600;
	}

	.session-no-unlocks {
		font-size: 12px;
		color: var(--text-muted);
	}

	.session-chips {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
		margin-top: 6px;
	}

	.session-ach-chip {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		max-width: 240px;
		min-width: 0;
		padding: 4px 10px 4px 5px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.session-ach-chip:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	.session-chip-icon {
		width: 18px;
		height: 18px;
		border-radius: 50%;
		object-fit: cover;
		flex-shrink: 0;
		transition:
			border-color 0.16s var(--ease-out),
			box-shadow 0.16s var(--ease-out);
	}

	.session-chip-icon.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 42%, transparent);
		box-shadow: 0 0 6px color-mix(in srgb, var(--rarity-color) 26%, transparent);
	}

	.session-chip-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 22%, transparent);
		box-shadow: 0 0 4px color-mix(in srgb, var(--rarity-color) 12%, transparent);
	}

	.session-chip-icon.has-rarity-glow:is(
			[data-rarity='epic'],
			[data-rarity='legendary'],
			[data-rarity='mythic']
		) {
		border-color: color-mix(in srgb, var(--rarity-color) 56%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 36%, transparent);
	}

	.session-ach-chip:hover .session-chip-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 64%, transparent);
		box-shadow: 0 0 9px color-mix(in srgb, var(--rarity-color) 40%, transparent);
	}

	.session-chip-name {
		min-width: 0;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* ── Right Meta Column ── */
	.event-meta {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 4px;
		flex-shrink: 0;
	}

	.event-time {
		font-size: 12px;
		color: var(--text-muted);
		white-space: nowrap;
	}

	.session-duration {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.rarity-metric {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.empty-copy {
		margin: 8px 0;
		font-size: 13px;
		color: var(--text-muted);
		text-align: center;
	}

	@keyframes groupIn {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.day-group {
			animation: none;
		}

		.chart-col.has-playtime:hover .chart-bar-fill,
		.pinned-row:hover,
		.session-ach-chip:hover {
			transform: none;
		}
	}

	@media (max-width: 720px) {
		.pinned-row {
			flex-direction: column;
			align-items: stretch;
		}

		.pinned-actions {
			justify-content: space-between;
			padding-left: 46px;
		}

		.chart-bars {
			gap: 6px;
		}
	}
</style>
