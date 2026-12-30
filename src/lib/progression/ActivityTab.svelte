<script lang="ts">
	// src/lib/progression/ActivityTab.svelte
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { SvelteDate, SvelteMap, SvelteSet } from 'svelte/reactivity';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import {
		games,
		computeGameProgress,
		getGameCompletionPct,
		getGameIconUrl,
		totalUnlockedAchievements,
		totalPlaytimeSeconds,
		formatPlaytime,
		type Achievement,
		type Game
	} from '$lib/stores/Games.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import { i18n } from '$lib/stores/i18n.js';

	type Timeframe = 'all' | '1y' | '6m' | '1m' | '1w';
	type BreakdownMode = 'playtime' | 'achievements';

	const TIMEFRAME_PILL_LABELS: Record<string, Record<Timeframe, string>> = {
		fr: { all: 'Tout', '1y': '1 an', '6m': '6 mois', '1m': '1 mois', '1w': '1 semaine' },
		en: { all: 'All', '1y': '1 year', '6m': '6 months', '1m': '1 month', '1w': '1 week' },
		es: { all: 'Todo', '1y': '1 año', '6m': '6 meses', '1m': '1 mes', '1w': '1 semana' },
		de: { all: 'Alle', '1y': '1 Jahr', '6m': '6 Monate', '1m': '1 Monat', '1w': '1 Woche' },
		it: { all: 'Tutto', '1y': '1 anno', '6m': '6 mesi', '1m': '1 mese', '1w': '1 settimana' }
	};

	let timeframe = $state<Timeframe>('all');
	let currentWindowOffset = $state(0);
	let breakdownMode = $state<BreakdownMode>('playtime');
	let showAllGames = $state(false);

	let curveContainerWidth = $state(0);
	let barContainerWidth = $state(0);
	let hoveredCurveIdx = $state<number | null>(null);
	let hoveredBarIdx = $state<number | null>(null);
	const failedIcons = new SvelteSet<string>();

	let timeframeItems = $derived.by<FilterPillItem[]>(() => {
		const map = TIMEFRAME_PILL_LABELS[$i18n.language] ?? TIMEFRAME_PILL_LABELS.fr;
		return [
			{ id: 'all', label: map.all },
			{ id: '1y', label: map['1y'] },
			{ id: '6m', label: map['6m'] },
			{ id: '1m', label: map['1m'] },
			{ id: '1w', label: map['1w'] }
		];
	});

	let breakdownItems = $derived<FilterPillItem[]>([
		{ id: 'playtime', label: $i18n.t('progression.byPlaytime') },
		{ id: 'achievements', label: $i18n.t('progression.byAchievements') }
	]);

	function handleTimeframeChange(id: string) {
		if (id === 'all' || id === '1y' || id === '6m' || id === '1m' || id === '1w') {
			timeframe = id;
			currentWindowOffset = 0;
		}
	}

	function handleBreakdownChange(id: string) {
		if (id === 'playtime' || id === 'achievements') {
			breakdownMode = id;
			hoveredBarIdx = null;
		}
	}

	function openGame(gameId: string) {
		selectedGameId.set(gameId);
		void goto(resolve('/(app)/games/[id]', { id: gameId }));
	}

	function getInitials(label: string): string {
		const words = label.trim().split(/\s+/).filter(Boolean);
		if (words.length === 0) return '?';
		if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
		return `${words[0][0]}${words[1][0]}`.toUpperCase();
	}

	function truncateLabel(text: string, maxChars: number): string {
		const trimmed = text.trim();
		if (trimmed.length <= maxChars) return trimmed;
		return `${trimmed.slice(0, Math.max(1, maxChars - 1)).trimEnd()}…`;
	}

	// --- Shared derived game & unlocked data ---
	let gameProgressList = $derived(
		$games.map((game) => ({
			game,
			progress: computeGameProgress(game.achievements ?? [], game.achievement_groups)
		}))
	);

	let allUnlockedAchievements = $derived.by(() => {
		const list: Array<Achievement & { gameName: string }> = [];
		for (const { game, progress } of gameProgressList) {
			for (const section of progress.sections) {
				for (const ach of section.achievements) {
					if (ach.unlocked) {
						list.push({ ...ach, gameName: game.name });
					}
				}
			}
		}
		return list.sort((a, b) => (b.unlocked_time ?? 0) - (a.unlocked_time ?? 0));
	});

	// --- Active time window bounds ---
	let windowBounds = $derived.by(() => {
		const now = new SvelteDate();
		const end = new SvelteDate(now.getTime());
		const start = new SvelteDate(now.getTime());

		if (timeframe === '1y') {
			start.setFullYear(now.getFullYear() - (currentWindowOffset + 1));
			end.setFullYear(now.getFullYear() - currentWindowOffset);
		} else if (timeframe === '6m') {
			start.setMonth(now.getMonth() - (currentWindowOffset + 1) * 6);
			end.setMonth(now.getMonth() - currentWindowOffset * 6);
		} else if (timeframe === '1m') {
			start.setMonth(now.getMonth() - (currentWindowOffset + 1));
			end.setMonth(now.getMonth() - currentWindowOffset);
		} else if (timeframe === '1w') {
			start.setDate(now.getDate() - (currentWindowOffset + 1) * 7);
			end.setDate(now.getDate() - currentWindowOffset * 7);
		}

		return {
			start,
			end,
			startSec: Math.floor(start.getTime() / 1000),
			endSec: Math.floor(end.getTime() / 1000)
		};
	});

	let timeframeRangeLabel = $derived.by(() => {
		if (timeframe === 'all') {
			return $i18n.t('stats.fullHistory');
		}
		const fmt = (d: SvelteDate) =>
			d.toLocaleDateString($i18n.locale, {
				day: 'numeric',
				month: 'short',
				year: timeframe === '1y' || timeframe === '6m' ? 'numeric' : undefined
			});
		return `${fmt(windowBounds.start)} – ${fmt(windowBounds.end)}`;
	});

	// --- 52-week Heatmap ---
	function toLocalDateKey(date: SvelteDate | Date): string {
		return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
			date.getDate()
		).padStart(2, '0')}`;
	}

	let heatmapData = $derived.by(() => {
		const unlocked = allUnlockedAchievements;
		const anchor = new SvelteDate();

		if (timeframe === '1y') {
			anchor.setFullYear(anchor.getFullYear() - currentWindowOffset);
		} else if (timeframe === '6m') {
			anchor.setMonth(anchor.getMonth() - currentWindowOffset * 6);
		} else if (timeframe === '1m') {
			anchor.setMonth(anchor.getMonth() - currentWindowOffset);
		} else if (timeframe === '1w') {
			anchor.setDate(anchor.getDate() - currentWindowOffset * 7);
		}
		anchor.setHours(23, 59, 59, 999);

		const lastSunday = new SvelteDate(anchor.getTime());
		lastSunday.setDate(anchor.getDate() - anchor.getDay());

		const startDate = new SvelteDate(lastSunday.getTime());
		startDate.setDate(lastSunday.getDate() - 51 * 7);
		startDate.setHours(0, 0, 0, 0);

		const dayMap = new SvelteMap<
			string,
			{ count: number; achievements: Array<Achievement & { gameName: string }> }
		>();
		for (const a of unlocked) {
			if (!a.unlocked_time) continue;
			const d = new SvelteDate(a.unlocked_time * 1000);
			if (Number.isNaN(d.getTime())) continue;
			const key = toLocalDateKey(d);
			let bucket = dayMap.get(key);
			if (!bucket) {
				bucket = { count: 0, achievements: [] };
				dayMap.set(key, bucket);
			}
			bucket.count++;
			bucket.achievements.push(a);
		}

		const actualNowMs = Date.now();
		const grid: Array<
			Array<{
				date: SvelteDate;
				key: string;
				count: number;
				level: 0 | 1 | 2 | 3 | 4;
				achievements: Array<Achievement & { gameName: string }>;
				isFuture: boolean;
			}>
		> = [];
		let totalInGrid = 0;

		for (let w = 0; w < 52; w++) {
			const col = [];
			for (let d = 0; d < 7; d++) {
				const date = new SvelteDate(startDate.getTime());
				date.setDate(startDate.getDate() + w * 7 + d);
				const key = toLocalDateKey(date);
				const dayData = dayMap.get(key) ?? { count: 0, achievements: [] };
				const isFuture = date.getTime() > actualNowMs;
				const count = isFuture ? 0 : dayData.count;
				totalInGrid += count;

				let level: 0 | 1 | 2 | 3 | 4 = 0;
				if (count >= 7) level = 4;
				else if (count >= 4) level = 3;
				else if (count >= 2) level = 2;
				else if (count >= 1) level = 1;

				col.push({
					date,
					key,
					count,
					level,
					achievements: isFuture ? [] : dayData.achievements,
					isFuture
				});
			}
			grid.push(col);
		}

		return { grid, totalInGrid };
	});

	let monthLabels = $derived([
		$i18n.t('stats.month.jan'),
		$i18n.t('stats.month.feb'),
		$i18n.t('stats.month.mar'),
		$i18n.t('stats.month.apr'),
		$i18n.t('stats.month.may'),
		$i18n.t('stats.month.jun'),
		$i18n.t('stats.month.jul'),
		$i18n.t('stats.month.aug'),
		$i18n.t('stats.month.sep'),
		$i18n.t('stats.month.oct'),
		$i18n.t('stats.month.nov'),
		$i18n.t('stats.month.dec')
	]);

	let heatmapMonths = $derived.by(() => {
		const labels: { label: string; colIndex: number }[] = [];
		let prevMonth = -1;
		let lastPlacedCol = -4;
		heatmapData.grid.forEach((col, i) => {
			if (!col || col.length === 0) return;
			const month = col[0].date.getMonth();
			if (month !== prevMonth) {
				prevMonth = month;
				if (i - lastPlacedCol >= 3) {
					labels.push({ label: monthLabels[month], colIndex: i });
					lastPlacedCol = i;
				}
			}
		});
		return labels;
	});

	// --- Cumulative Progress Curve ---
	interface CurvePoint {
		x: number;
		y: number;
		px: number;
		py: number;
		date: SvelteDate;
		count: number;
	}

	let cumulativeRaw = $derived.by(() => {
		const sorted = [...allUnlockedAchievements]
			.filter((a) => (a.unlocked_time ?? 0) > 0)
			.sort((a, b) => (a.unlocked_time ?? 0) - (b.unlocked_time ?? 0));
		if (sorted.length === 0) return { points: [] as Array<{ x: number; y: number }>, gained: 0 };

		let running = 0;
		const fullHistory: Array<{ x: number; y: number }> = [];
		for (const a of sorted) {
			running++;
			fullHistory.push({ x: a.unlocked_time ?? 0, y: running });
		}

		if (timeframe === 'all') {
			const nowSec = Math.floor(Date.now() / 1000);
			if (fullHistory[fullHistory.length - 1].x < nowSec) {
				fullHistory.push({ x: nowSec, y: running });
			}
			return { points: fullHistory, gained: running };
		}

		const { startSec, endSec } = windowBounds;
		const inWindow = fullHistory.filter((p) => p.x >= startSec && p.x <= endSec);
		const countAtStart = fullHistory.filter((p) => p.x < startSec).length;
		const endCount = inWindow.length > 0 ? inWindow[inWindow.length - 1].y : countAtStart;

		return {
			points: [{ x: startSec, y: countAtStart }, ...inWindow, { x: endSec, y: endCount }],
			gained: Math.max(0, endCount - countAtStart)
		};
	});

	let curveChart = $derived.by(() => {
		const width = Math.max(320, curveContainerWidth || 760);
		const height = 224;
		const pad = { top: 16, right: 16, bottom: 28, left: 46 };
		const plotW = Math.max(10, width - pad.left - pad.right);
		const plotH = Math.max(10, height - pad.top - pad.bottom);

		const raw = cumulativeRaw.points;
		if (raw.length === 0) {
			return {
				width,
				height,
				pad,
				plotW,
				plotH,
				linePath: '',
				areaPath: '',
				points: [] as CurvePoint[],
				yTicks: [] as Array<{ value: number; py: number }>,
				xTicks: [] as Array<{ label: string; px: number }>
			};
		}

		// Downsample smoothly if very dense to keep SVG crisp and hover fast
		let sampled = raw;
		const maxPts = 220;
		if (raw.length > maxPts) {
			const step = (raw.length - 1) / (maxPts - 1);
			const next: Array<{ x: number; y: number }> = [];
			for (let i = 0; i < maxPts; i++) {
				next.push(raw[Math.round(i * step)]);
			}
			sampled = next;
		}

		const minX = sampled[0].x;
		const maxX = sampled[sampled.length - 1].x;
		const xRange = Math.max(1, maxX - minX);

		const minY = Math.min(...sampled.map((p) => p.y));
		const maxY = Math.max(...sampled.map((p) => p.y), 1);
		const rawYRange = maxY - minY;
		const displayMinY = Math.max(0, Math.floor(minY - rawYRange * 0.08));
		const displayMaxY = Math.ceil(maxY + Math.max(rawYRange * 0.12, 2));
		const displayYRange = Math.max(1, displayMaxY - displayMinY);

		const points: CurvePoint[] = sampled.map((p) => {
			const px = pad.left + ((p.x - minX) / xRange) * plotW;
			const py = pad.top + plotH - ((p.y - displayMinY) / displayYRange) * plotH;
			return {
				x: p.x,
				y: p.y,
				px: Number.isFinite(px) ? px : pad.left,
				py: Number.isFinite(py) ? py : pad.top + plotH,
				date: new SvelteDate(p.x * 1000),
				count: p.y
			};
		});

		const linePath = points
			.map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.px.toFixed(2)} ${p.py.toFixed(2)}`)
			.join(' ');
		const first = points[0];
		const last = points[points.length - 1];
		const baseY = (pad.top + plotH).toFixed(2);
		const areaPath = `${linePath} L ${last.px.toFixed(2)} ${baseY} L ${first.px.toFixed(2)} ${baseY} Z`;

		const yTickCount = 4;
		const yTicks: Array<{ value: number; py: number }> = [];
		for (let i = 0; i <= yTickCount; i++) {
			const ratio = i / yTickCount;
			const val = Math.round(displayMinY + ratio * displayYRange);
			const py = pad.top + plotH - ratio * plotH;
			yTicks.push({ value: val, py });
		}

		const xTickCount = Math.min(5, Math.max(2, Math.floor(plotW / 140)));
		const xTicks: Array<{ label: string; px: number }> = [];
		for (let i = 0; i < xTickCount; i++) {
			const ratio = xTickCount === 1 ? 0 : i / (xTickCount - 1);
			const ts = minX + ratio * xRange;
			const d = new SvelteDate(ts * 1000);
			const label = d.toLocaleDateString($i18n.locale, {
				day: timeframe === '1w' || timeframe === '1m' ? 'numeric' : undefined,
				month: 'short',
				year: timeframe === 'all' || timeframe === '1y' ? '2-digit' : undefined
			});
			xTicks.push({ label, px: pad.left + ratio * plotW });
		}

		return { width, height, pad, plotW, plotH, linePath, areaPath, points, yTicks, xTicks };
	});

	function handleCurveMouseMove(event: MouseEvent) {
		if (curveChart.points.length === 0) return;
		const svg = event.currentTarget as SVGSVGElement;
		const rect = svg.getBoundingClientRect();
		const relX = event.clientX - rect.left;

		let nearestIdx = 0;
		let minDist = Infinity;
		for (let i = 0; i < curveChart.points.length; i++) {
			const d = Math.abs(curveChart.points[i].px - relX);
			if (d < minDist) {
				minDist = d;
				nearestIdx = i;
			}
		}

		hoveredCurveIdx = nearestIdx;
		const p = curveChart.points[nearestIdx];
		showTooltip(
			event,
			p.date.toLocaleDateString($i18n.locale, {
				day: 'numeric',
				month: 'short',
				year: 'numeric',
				hour: '2-digit',
				minute: '2-digit'
			}),
			$i18n.t('stats.cumulativeAchievements', { count: p.count })
		);
	}

	function handleCurveMouseLeave() {
		hoveredCurveIdx = null;
		hideTooltip();
	}

	// --- Kuro-style Playtime / Achievements by Game ---
	interface GameBreakdownRow {
		game: Game;
		playtimeSeconds: number;
		unlockedAll: number;
		totalAll: number;
		pct: number;
		isPlatinum: boolean;
		metricValue: number;
		sharePct: number;
		barWidthPct: number;
		formattedValue: string;
		rightPctText: string;
	}

	let gameBreakdown = $derived.by(() => {
		const raw = gameProgressList.map(({ game, progress }) => {
			const totalAll = game.achievements?.length ? progress.totalAll : game.achievements_total || 0;
			return {
				game,
				playtimeSeconds: game.playtime_seconds ?? 0,
				unlockedAll: progress.unlockedAll,
				totalAll,
				pct: getGameCompletionPct(game),
				isPlatinum: progress.isPlatinum
			};
		});

		const sorted = [...raw].sort((a, b) => {
			if (breakdownMode === 'playtime') {
				if (b.playtimeSeconds !== a.playtimeSeconds) return b.playtimeSeconds - a.playtimeSeconds;
				if (b.unlockedAll !== a.unlockedAll) return b.unlockedAll - a.unlockedAll;
				return a.game.name.localeCompare(b.game.name);
			}
			if (b.unlockedAll !== a.unlockedAll) return b.unlockedAll - a.unlockedAll;
			if (b.pct !== a.pct) return b.pct - a.pct;
			return a.game.name.localeCompare(b.game.name);
		});

		const totalMetric = sorted.reduce(
			(acc, item) => acc + (breakdownMode === 'playtime' ? item.playtimeSeconds : item.unlockedAll),
			0
		);
		const maxMetric = Math.max(
			...sorted.map((item) =>
				breakdownMode === 'playtime' ? item.playtimeSeconds : item.unlockedAll
			),
			1
		);

		const rows: GameBreakdownRow[] = sorted.map((item) => {
			const metricValue = breakdownMode === 'playtime' ? item.playtimeSeconds : item.unlockedAll;
			const sharePct = totalMetric > 0 ? Math.round((metricValue / totalMetric) * 1000) / 10 : 0;
			const barWidthPct =
				breakdownMode === 'playtime'
					? totalMetric > 0
						? Math.max(metricValue > 0 ? 2 : 0, (metricValue / maxMetric) * 100)
						: 0
					: Math.min(100, Math.max(0, item.isPlatinum ? 100 : item.pct));

			const formattedValue =
				breakdownMode === 'playtime'
					? formatPlaytime(item.playtimeSeconds)
					: `${item.unlockedAll}/${item.totalAll}`;

			const rightPctText =
				breakdownMode === 'playtime'
					? `${Math.round(sharePct)}%`
					: `${Math.round(item.isPlatinum ? 100 : item.pct)}%`;

			return {
				...item,
				metricValue,
				sharePct,
				barWidthPct,
				formattedValue,
				rightPctText
			};
		});

		const nonZero = rows.filter((r) => r.metricValue > 0);
		const topBars = (nonZero.length > 0 ? nonZero : rows).slice(0, 8);
		const topMax = Math.max(...topBars.map((b) => b.metricValue), 1);

		return {
			rows,
			topBars,
			topMax,
			totalMetric
		};
	});

	let visibleBreakdownRows = $derived(
		showAllGames ? gameBreakdown.rows : gameBreakdown.rows.slice(0, 12)
	);

	let barSvgGeom = $derived.by(() => {
		const width = Math.max(320, barContainerWidth || 760);
		const height = 228;
		const pad = { top: 28, right: 16, bottom: 38, left: 16 };
		const plotW = Math.max(40, width - pad.left - pad.right);
		const plotH = Math.max(40, height - pad.top - pad.bottom);
		const count = Math.max(1, gameBreakdown.topBars.length);
		const slotW = plotW / count;
		const barW = Math.min(68, Math.max(22, slotW * 0.62));
		return { width, height, pad, plotW, plotH, slotW, barW };
	});

	// --- Floating Tooltip ---
	let tooltip = $state({
		show: false,
		x: 0,
		y: 0,
		title: '',
		value: '',
		sub: '',
		list: [] as string[]
	});

	function showTooltip(e: MouseEvent, title: string, value: string, sub = '', list: string[] = []) {
		const vw = typeof window !== 'undefined' ? window.innerWidth : 1280;
		const vh = typeof window !== 'undefined' ? window.innerHeight : 720;
		const approxW = 240;
		const approxH = list.length > 0 ? 180 : 88;
		const x =
			e.clientX + 14 + approxW > vw ? Math.max(12, e.clientX - approxW - 14) : e.clientX + 14;
		const y =
			e.clientY + 14 + approxH > vh ? Math.max(12, e.clientY - approxH - 14) : e.clientY + 14;
		tooltip = { show: true, x, y, title, value, sub, list };
	}

	function hideTooltip() {
		tooltip.show = false;
	}
</script>

<div class="activity-tab">
	{#if tooltip.show}
		<div class="kuro-tooltip" style:left="{tooltip.x}px" style:top="{tooltip.y}px" role="status">
			<div class="tooltip-title">{tooltip.title}</div>
			<div class="tooltip-value tabular-nums">{tooltip.value}</div>
			{#if tooltip.sub}
				<div class="tooltip-sub tabular-nums">{tooltip.sub}</div>
			{/if}
			{#if tooltip.list.length > 0}
				<ul class="tooltip-list">
					{#each tooltip.list.slice(0, 6) as item, i (i)}
						<li>{item}</li>
					{/each}
					{#if tooltip.list.length > 6}
						<li class="tooltip-more">
							{$i18n.t('stats.andMore', { count: tooltip.list.length - 6 })}
						</li>
					{/if}
				</ul>
			{/if}
		</div>
	{/if}

	<!-- Timeframe FilterPills + Window Prev/Next Arrows -->
	<div class="activity-toolbar">
		<FilterPills
			items={timeframeItems}
			activeId={timeframe}
			onchange={handleTimeframeChange}
			size="sm"
			ariaLabel={$i18n.t('progression.tab.activity')}
		/>

		{#if timeframe !== 'all'}
			<div class="window-controls">
				<span class="window-range tabular-nums">{timeframeRangeLabel}</span>
				<div class="window-arrows">
					<button
						type="button"
						class="arrow-btn"
						aria-label={$i18n.t('stats.previous')}
						onclick={() => (currentWindowOffset += 1)}
					>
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
							<path d="M15 18l-6-6 6-6" />
						</svg>
					</button>
					<button
						type="button"
						class="arrow-btn"
						aria-label={$i18n.t('stats.next')}
						disabled={currentWindowOffset === 0}
						onclick={() => (currentWindowOffset = Math.max(0, currentWindowOffset - 1))}
					>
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
							<path d="M9 18l6-6-6-6" />
						</svg>
					</button>
				</div>
			</div>
		{/if}
	</div>

	<!-- 52-week Heatmap BentoCard (Pure Grayscale/White Levels) -->
	<BentoCard
		title={$i18n.t('progression.heatmapTitle')}
		subtitle={$i18n.t('stats.achievementsOver52Weeks', { count: heatmapData.totalInGrid })}
		padding="md"
	>
		{#snippet headerRight()}
			<div class="heatmap-legend" aria-hidden="true">
				<span>{$i18n.t('stats.less')}</span>
				<span class="legend-cell heat-0"></span>
				<span class="legend-cell heat-1"></span>
				<span class="legend-cell heat-2"></span>
				<span class="legend-cell heat-3"></span>
				<span class="legend-cell heat-4"></span>
				<span>{$i18n.t('stats.more')}</span>
			</div>
		{/snippet}

		<div class="heatmap-scroll">
			<div class="heatmap-board">
				<div class="heatmap-y-axis" aria-hidden="true">
					<span class="y-day" style:grid-row="1">{$i18n.t('stats.daySun')}</span>
					<span class="y-day" style:grid-row="2">{$i18n.t('stats.dayMon')}</span>
					<span class="y-day" style:grid-row="4">{$i18n.t('stats.dayWed')}</span>
					<span class="y-day" style:grid-row="6">{$i18n.t('stats.dayFri')}</span>
				</div>

				<div class="heatmap-main">
					<div class="heatmap-months" aria-hidden="true">
						{#each heatmapMonths as m (m.colIndex)}
							<span class="month-tag" style:grid-column={m.colIndex + 1}>{m.label}</span>
						{/each}
					</div>

					<div class="heatmap-grid" role="grid" aria-label={$i18n.t('progression.heatmapTitle')}>
						{#each heatmapData.grid as col, colIdx (colIdx)}
							<div class="heatmap-col" role="row">
								{#each col as cell (cell.key)}
									<div
										class="heat-cell heat-{cell.level}"
										class:is-future={cell.isFuture}
										role="gridcell"
										tabindex="-1"
										aria-label={`${cell.date.toLocaleDateString($i18n.locale, {
											day: 'numeric',
											month: 'short',
											year: 'numeric'
										})}: ${$i18n.t('stats.achievementsCount', { count: cell.count })}`}
										onmouseenter={(e) => {
											if (cell.isFuture) return;
											showTooltip(
												e,
												cell.date.toLocaleDateString($i18n.locale, {
													day: 'numeric',
													month: 'long',
													year: 'numeric'
												}),
												$i18n.t('stats.achievementsCount', { count: cell.count }),
												'',
												cell.achievements.map((a) => `${a.name} (${a.gameName})`)
											);
										}}
										onmousemove={(e) => {
											if (cell.isFuture || !tooltip.show) return;
											showTooltip(
												e,
												cell.date.toLocaleDateString($i18n.locale, {
													day: 'numeric',
													month: 'long',
													year: 'numeric'
												}),
												$i18n.t('stats.achievementsCount', { count: cell.count }),
												'',
												cell.achievements.map((a) => `${a.name} (${a.gameName})`)
											);
										}}
										onmouseleave={hideTooltip}
									></div>
								{/each}
							</div>
						{/each}
					</div>
				</div>
			</div>
		</div>
	</BentoCard>

	<!-- Cumulative Progress Curve BentoCard -->
	<BentoCard
		title={$i18n.t('progression.cumulativeTitle')}
		subtitle={timeframeRangeLabel}
		padding="md"
	>
		{#snippet headerRight()}
			<div class="curve-metrics tabular-nums">
				<span class="curve-metric-badge">
					+{cumulativeRaw.gained.toLocaleString($i18n.locale)}
				</span>
				<span class="curve-metric-total">
					{$totalUnlockedAchievements.toLocaleString($i18n.locale)}
				</span>
			</div>
		{/snippet}

		<div class="curve-wrap" bind:clientWidth={curveContainerWidth}>
			{#if curveChart.points.length > 0 && curveChart.linePath}
				<!-- svelte-ignore a11y_no_static_element_interactions -->
				<svg
					class="curve-svg"
					width="100%"
					height={curveChart.height}
					viewBox="0 0 {curveChart.width} {curveChart.height}"
					onmousemove={handleCurveMouseMove}
					onmouseleave={handleCurveMouseLeave}
				>
					<defs>
						<linearGradient id="kuro-curve-grad" x1="0%" y1="0%" x2="0%" y2="100%">
							<stop offset="0%" stop-color="var(--accent)" stop-opacity="0.22" />
							<stop offset="100%" stop-color="var(--accent)" stop-opacity="0" />
						</linearGradient>
					</defs>

					<!-- Subtle horizontal gridlines + Y labels -->
					{#each curveChart.yTicks as tick, idx (idx)}
						<line
							x1={curveChart.pad.left}
							x2={curveChart.width - curveChart.pad.right}
							y1={tick.py}
							y2={tick.py}
							class="chart-gridline"
						/>
						<text
							x={curveChart.pad.left - 8}
							y={tick.py + 3.5}
							text-anchor="end"
							class="axis-label tabular-nums"
						>
							{tick.value.toLocaleString($i18n.locale)}
						</text>
					{/each}

					<!-- X axis labels -->
					{#each curveChart.xTicks as tick, idx (idx)}
						<text
							x={tick.px}
							y={curveChart.height - 6}
							text-anchor={idx === 0
								? 'start'
								: idx === curveChart.xTicks.length - 1
									? 'end'
									: 'middle'}
							class="axis-label tabular-nums"
						>
							{tick.label}
						</text>
					{/each}

					<!-- Area fill & crisp 2px white line -->
					<path d={curveChart.areaPath} fill="url(#kuro-curve-grad)" />
					<path d={curveChart.linePath} class="curve-line" />

					<!-- Sparse points when <= 36 points -->
					{#if curveChart.points.length <= 36}
						{#each curveChart.points as pt, idx (pt.x + '-' + idx)}
							<circle cx={pt.px} cy={pt.py} r="2.5" class="curve-dot" />
						{/each}
					{/if}

					<!-- Active hover crosshair & highlighted dot -->
					{#if hoveredCurveIdx !== null && curveChart.points[hoveredCurveIdx]}
						{@const activePt = curveChart.points[hoveredCurveIdx]}
						<line
							x1={activePt.px}
							x2={activePt.px}
							y1={curveChart.pad.top}
							y2={curveChart.pad.top + curveChart.plotH}
							class="hover-guide"
						/>
						<circle cx={activePt.px} cy={activePt.py} r="4.5" class="curve-dot-active" />
					{/if}
				</svg>
			{:else}
				<div class="empty-state">{$i18n.t('stats.notEnoughData')}</div>
			{/if}
		</div>
	</BentoCard>

	<!-- Kuro-style Playtime / Achievements by Game BentoCard -->
	<BentoCard
		title={$i18n.t('progression.gamesBreakdownTitle')}
		subtitle={breakdownMode === 'playtime'
			? `${formatPlaytime($totalPlaytimeSeconds)} · ${$i18n.t('stats.gamesCount', { count: $games.length })}`
			: `${$totalUnlockedAchievements.toLocaleString($i18n.locale)} ${$i18n.t('stats.unlockedAchievementsLabel')} · ${$i18n.t('stats.gamesCount', { count: $games.length })}`}
		padding="md"
	>
		{#snippet headerRight()}
			<FilterPills
				size="sm"
				items={breakdownItems}
				activeId={breakdownMode}
				onchange={handleBreakdownChange}
				ariaLabel={$i18n.t('progression.gamesBreakdownTitle')}
			/>
		{/snippet}

		{#if gameBreakdown.rows.length === 0}
			<div class="empty-state">{$i18n.t('stats.notEnoughData')}</div>
		{:else}
			<!-- Top Visual: SVG Vertical Rounded Bars with Diagonal Kuro Hatch Pattern -->
			<div class="hatch-chart-wrap" bind:clientWidth={barContainerWidth}>
				<svg
					class="hatch-svg"
					width="100%"
					height={barSvgGeom.height}
					viewBox="0 0 {barSvgGeom.width} {barSvgGeom.height}"
					role="img"
					aria-label={$i18n.t('progression.gamesBreakdownTitle')}
				>
					<defs>
						<pattern
							id="kuro-hatch"
							width="10"
							height="10"
							patternUnits="userSpaceOnUse"
							patternTransform="rotate(45)"
						>
							<rect width="10" height="10" class="hatch-bg" />
							<line x1="0" y1="0" x2="0" y2="10" class="hatch-line" stroke-width="2.5" />
						</pattern>
						<pattern
							id="kuro-hatch-peak"
							width="10"
							height="10"
							patternUnits="userSpaceOnUse"
							patternTransform="rotate(45)"
						>
							<rect width="10" height="10" class="hatch-peak-bg" />
							<line x1="0" y1="0" x2="0" y2="10" class="hatch-peak-line" stroke-width="3.5" />
						</pattern>
					</defs>

					<!-- Subtle horizontal reference lines -->
					{#each [0, 0.33, 0.66, 1] as ratio (ratio)}
						{@const ly = barSvgGeom.pad.top + barSvgGeom.plotH * (1 - ratio)}
						<line
							x1={barSvgGeom.pad.left}
							x2={barSvgGeom.width - barSvgGeom.pad.right}
							y1={ly}
							y2={ly}
							class="chart-gridline"
						/>
					{/each}

					{#each gameBreakdown.topBars as bar, idx (bar.game.id)}
						{@const isPeak = idx === 0 && bar.metricValue > 0}
						{@const isHovered = hoveredBarIdx === idx}
						{@const cx = barSvgGeom.pad.left + barSvgGeom.slotW * (idx + 0.5)}
						{@const x = cx - barSvgGeom.barW / 2}
						{@const ratio = bar.metricValue > 0 ? bar.metricValue / gameBreakdown.topMax : 0}
						{@const barH =
							bar.metricValue > 0 ? Math.max(14, Math.round(ratio * barSvgGeom.plotH)) : 4}
						{@const y = barSvgGeom.pad.top + barSvgGeom.plotH - barH}
						{@const maxChars = Math.max(6, Math.floor(barSvgGeom.slotW / 7.2))}
						<g
							class="hatch-bar-group"
							class:is-peak={isPeak}
							class:is-hovered={isHovered}
							role="button"
							tabindex="0"
							aria-label={`${bar.game.name}: ${bar.formattedValue}`}
							onclick={() => openGame(bar.game.id)}
							onkeydown={(e) => {
								if (e.key === 'Enter' || e.key === ' ') {
									e.preventDefault();
									openGame(bar.game.id);
								}
							}}
							onmouseenter={(e) => {
								hoveredBarIdx = idx;
								showTooltip(
									e,
									bar.game.name,
									breakdownMode === 'playtime'
										? `${formatPlaytime(bar.playtimeSeconds)} (${Math.round(bar.sharePct)}%)`
										: `${bar.unlockedAll} / ${bar.totalAll} (${Math.round(bar.isPlatinum ? 100 : bar.pct)}%)`,
									breakdownMode === 'playtime'
										? `${bar.unlockedAll}/${bar.totalAll} · ${Math.round(bar.isPlatinum ? 100 : bar.pct)}%`
										: formatPlaytime(bar.playtimeSeconds)
								);
							}}
							onmousemove={(e) => {
								if (!tooltip.show) return;
								showTooltip(
									e,
									bar.game.name,
									breakdownMode === 'playtime'
										? `${formatPlaytime(bar.playtimeSeconds)} (${Math.round(bar.sharePct)}%)`
										: `${bar.unlockedAll} / ${bar.totalAll} (${Math.round(bar.isPlatinum ? 100 : bar.pct)}%)`,
									breakdownMode === 'playtime'
										? `${bar.unlockedAll}/${bar.totalAll} · ${Math.round(bar.isPlatinum ? 100 : bar.pct)}%`
										: formatPlaytime(bar.playtimeSeconds)
								);
							}}
							onmouseleave={() => {
								hoveredBarIdx = null;
								hideTooltip();
							}}
						>
							<rect
								{x}
								{y}
								width={barSvgGeom.barW}
								height={barH}
								rx="8"
								ry="8"
								fill={isPeak || isHovered ? 'url(#kuro-hatch-peak)' : 'url(#kuro-hatch)'}
								class="hatch-bar-rect"
							/>
							<text
								x={cx}
								y={y - 8}
								text-anchor="middle"
								class="bar-val-label tabular-nums"
								class:is-bright={isPeak || isHovered}
							>
								{breakdownMode === 'playtime'
									? formatPlaytime(bar.playtimeSeconds)
									: bar.unlockedAll}
							</text>
							<text
								x={cx}
								y={barSvgGeom.height - 12}
								text-anchor="middle"
								class="bar-game-label"
								class:is-bright={isPeak || isHovered}
							>
								{truncateLabel(bar.game.name, maxChars)}
							</text>
						</g>
					{/each}
				</svg>
			</div>

			<!-- Bottom List: Clean horizontal rows clickable to /games/[id] -->
			{#key breakdownMode}
				<div class="breakdown-list">
					{#each visibleBreakdownRows as row (row.game.id)}
						{@const iconUrl = getGameIconUrl(row.game)}
						{@const hasIcon = Boolean(iconUrl) && !failedIcons.has(iconUrl)}
						<button type="button" class="breakdown-row" onclick={() => openGame(row.game.id)}>
							{#if hasIcon}
								<img
									class="row-game-icon"
									src={iconUrl}
									alt={row.game.name}
									loading="lazy"
									decoding="async"
									onerror={() => failedIcons.add(iconUrl)}
								/>
							{:else}
								<span class="row-game-fallback" aria-hidden="true">
									{getInitials(row.game.name)}
								</span>
							{/if}

							<div class="row-center">
								<div class="row-name-line">
									<span class="row-game-name">{row.game.name}</span>
									{#if row.isPlatinum}
										<span class="row-plat-dot" title="100%" aria-hidden="true"></span>
									{/if}
								</div>
								<div class="row-bar-track" aria-hidden="true">
									<div
										class="row-bar-fill"
										class:is-gold={row.isPlatinum}
										style:width="{row.barWidthPct}%"
									></div>
								</div>
							</div>

							<div class="row-right tabular-nums">
								<span class="row-primary-val">{row.formattedValue}</span>
								<span class="row-pct" class:is-gold={row.isPlatinum}>{row.rightPctText}</span>
							</div>
						</button>
					{/each}
				</div>
			{/key}

			{#if gameBreakdown.rows.length > 12}
				<div class="breakdown-footer">
					<button
						type="button"
						class="expand-btn tabular-nums"
						onclick={() => (showAllGames = !showAllGames)}
					>
						{showAllGames
							? $i18n.t('stats.less')
							: `${$i18n.t('stats.more')} (${gameBreakdown.rows.length - 12})`}
					</button>
				</div>
			{/if}
		{/if}
	</BentoCard>
</div>

<style>
	.activity-tab {
		display: flex;
		flex-direction: column;
		gap: 20px;
		min-width: 0;
	}

	/* --- Floating Tooltip --- */
	.kuro-tooltip {
		position: fixed;
		z-index: 950;
		pointer-events: none;
		max-width: 260px;
		padding: 10px 12px;
		border-radius: var(--radius-md);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-hover);
		box-shadow: var(--shadow-floating);
		display: flex;
		flex-direction: column;
		gap: 3px;
		animation: tooltipIn 140ms var(--ease-out);
	}

	.tooltip-title {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.tooltip-value {
		font-size: 13px;
		font-weight: 700;
		color: var(--text-primary);
	}

	.tooltip-sub {
		font-size: 11px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.tooltip-list {
		list-style: none;
		margin: 5px 0 0;
		padding: 6px 0 0;
		border-top: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		gap: 3px;
		font-size: 11px;
		color: var(--text-secondary);
	}

	.tooltip-list li {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.tooltip-more {
		color: var(--text-muted);
		font-weight: 600;
	}

	/* --- Toolbar --- */
	.activity-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}

	.window-controls {
		display: inline-flex;
		align-items: center;
		gap: 10px;
	}

	.window-range {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.window-arrows {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 3px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
	}

	.arrow-btn {
		width: 28px;
		height: 28px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			color 0.14s var(--ease-out),
			transform 0.14s var(--ease-out);
	}

	.arrow-btn:hover:not(:disabled) {
		background: var(--bg-surface-elevated);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	.arrow-btn:disabled {
		opacity: 0.32;
		cursor: not-allowed;
	}

	/* --- 52-week Grayscale Heatmap --- */
	.heatmap-legend {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: 11px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.legend-cell {
		width: 11px;
		height: 11px;
		border-radius: 3px;
		display: inline-block;
	}

	.heatmap-scroll {
		overflow-x: auto;
		padding-bottom: 4px;
	}

	.heatmap-board {
		display: grid;
		grid-template-columns: 30px minmax(640px, 1fr);
		gap: 8px;
		align-items: end;
	}

	.heatmap-y-axis {
		display: grid;
		grid-template-rows: repeat(7, 1fr);
		gap: 3px;
		align-items: center;
		padding-bottom: 1px;
		height: calc(7 * 13px + 6 * 3px);
	}

	.y-day {
		font-size: 10px;
		font-weight: 500;
		color: var(--text-muted);
		line-height: 1;
	}

	.heatmap-main {
		display: flex;
		flex-direction: column;
		gap: 6px;
		min-width: 0;
	}

	.heatmap-months {
		display: grid;
		grid-template-columns: repeat(52, minmax(10px, 1fr));
		gap: 3px;
		height: 14px;
		align-items: center;
	}

	.month-tag {
		font-size: 10.5px;
		font-weight: 500;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: visible;
	}

	.heatmap-grid {
		display: grid;
		grid-template-columns: repeat(52, minmax(10px, 1fr));
		gap: 3px;
	}

	.heatmap-col {
		display: grid;
		grid-template-rows: repeat(7, 13px);
		gap: 3px;
	}

	.heat-cell {
		width: 100%;
		height: 13px;
		border-radius: 3px;
		transition:
			transform 0.12s var(--ease-out),
			outline-color 0.12s var(--ease-out);
	}

	.heat-cell:not(.is-future):hover {
		transform: scale(1.18);
		outline: 1px solid color-mix(in srgb, var(--accent) 70%, transparent);
		outline-offset: 1px;
		position: relative;
		z-index: 2;
	}

	.heat-cell.is-future {
		opacity: 0.28;
		pointer-events: none;
	}

	.heat-0 {
		background: var(--heat-0);
	}
	.heat-1 {
		background: var(--heat-1);
	}
	.heat-2 {
		background: var(--heat-2);
	}
	.heat-3 {
		background: var(--heat-3);
	}
	.heat-4 {
		background: var(--heat-4);
	}

	/* --- Cumulative Curve --- */
	.curve-metrics {
		display: inline-flex;
		align-items: center;
		gap: 8px;
	}

	.curve-metric-badge {
		font-size: 11.5px;
		font-weight: 700;
		color: var(--active-text);
		background: var(--active-bg);
		padding: 2px 9px;
		border-radius: var(--radius-pill);
	}

	.curve-metric-total {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.curve-wrap {
		width: 100%;
		min-width: 0;
	}

	.curve-svg {
		display: block;
		overflow: visible;
	}

	.chart-gridline {
		stroke: rgba(255, 255, 255, 0.06);
		stroke-width: 1;
	}

	:global([data-theme='light']) .chart-gridline {
		stroke: rgba(24, 24, 27, 0.08);
	}

	.axis-label {
		fill: var(--text-muted);
		font-size: 10.5px;
		font-weight: 500;
	}

	.curve-line {
		fill: none;
		stroke: var(--accent);
		stroke-width: 2;
		stroke-linecap: round;
		stroke-linejoin: round;
	}

	.curve-dot {
		fill: var(--accent);
		opacity: 0.78;
	}

	.hover-guide {
		stroke: rgba(255, 255, 255, 0.22);
		stroke-width: 1;
		stroke-dasharray: 3 3;
	}

	:global([data-theme='light']) .hover-guide {
		stroke: rgba(24, 24, 27, 0.22);
	}

	.curve-dot-active {
		fill: var(--accent);
		stroke: var(--bg-base);
		stroke-width: 2;
	}

	/* --- Kuro Hatch Vertical Bars --- */
	.hatch-chart-wrap {
		width: 100%;
		min-width: 0;
	}

	.hatch-svg {
		display: block;
		overflow: visible;
	}

	.hatch-bg {
		fill: #2a2a2a;
	}

	.hatch-line {
		stroke: rgba(255, 255, 255, 0.22);
	}

	.hatch-peak-bg {
		fill: color-mix(in srgb, var(--accent) 68%, var(--bg-base));
	}

	.hatch-peak-line {
		stroke: var(--accent);
	}

	:global([data-theme='light']) .hatch-bg {
		fill: #e4e4e7;
	}

	:global([data-theme='light']) .hatch-line {
		stroke: rgba(24, 24, 27, 0.16);
	}

	.hatch-bar-group {
		cursor: pointer;
		outline: none;
	}

	.hatch-bar-rect {
		stroke: rgba(255, 255, 255, 0.1);
		stroke-width: 1;
		transform-box: fill-box;
		transform-origin: center bottom;
		transition:
			opacity 0.16s var(--ease-out),
			stroke 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	:global([data-theme='light']) .hatch-bar-rect {
		stroke: rgba(24, 24, 27, 0.12);
	}

	.hatch-bar-group.is-hovered .hatch-bar-rect {
		transform: translateY(-2px);
	}

	.hatch-bar-group.is-peak .hatch-bar-rect,
	.hatch-bar-group.is-hovered .hatch-bar-rect,
	.hatch-bar-group:focus-visible .hatch-bar-rect {
		stroke: var(--accent);
		stroke-width: 1.25;
	}

	.bar-val-label {
		fill: var(--text-secondary);
		font-size: 11px;
		font-weight: 600;
		transition: fill 0.16s var(--ease-out);
	}

	.bar-game-label {
		fill: var(--text-muted);
		font-size: 11px;
		font-weight: 500;
		transition: fill 0.16s var(--ease-out);
	}

	.bar-val-label.is-bright,
	.bar-game-label.is-bright {
		fill: var(--text-primary);
		font-weight: 700;
	}

	/* --- Bottom Horizontal Game Rows --- */
	.breakdown-list {
		margin-top: 12px;
		padding-top: 14px;
		border-top: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		gap: 4px;
		animation: listFadeIn 200ms var(--ease-out);
	}

	.breakdown-row {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 8px 10px;
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		text-align: left;
		cursor: pointer;
		min-width: 0;
		transition:
			background 0.15s var(--ease-out),
			border-color 0.15s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.breakdown-row:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-subtle);
		transform: translateX(2px);
	}

	.row-game-icon,
	.row-game-fallback {
		width: 32px;
		height: 32px;
		border-radius: 7px;
		flex-shrink: 0;
	}

	.row-game-icon {
		object-fit: cover;
		display: block;
		background: var(--bg-floating-solid);
	}

	.row-game-fallback {
		display: flex;
		align-items: center;
		justify-content: center;
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
		font-size: 11px;
		font-weight: 700;
	}

	.row-center {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.row-name-line {
		display: flex;
		align-items: center;
		gap: 7px;
		min-width: 0;
	}

	.row-game-name {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.row-plat-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--gold);
		flex-shrink: 0;
	}

	.row-bar-track {
		width: 100%;
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.row-bar-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width 0.3s var(--ease-out);
	}

	.row-bar-fill.is-gold {
		background: var(--gold);
	}

	.row-right {
		display: flex;
		align-items: baseline;
		justify-content: flex-end;
		gap: 10px;
		flex-shrink: 0;
		min-width: 110px;
	}

	.row-primary-val {
		font-size: 12.5px;
		font-weight: 600;
		color: var(--text-primary);
	}

	.row-pct {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-muted);
		min-width: 34px;
		text-align: right;
	}

	.row-pct.is-gold {
		color: var(--gold);
	}

	.breakdown-footer {
		display: flex;
		justify-content: center;
		padding-top: 10px;
	}

	.expand-btn {
		height: 30px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		transition:
			color 0.14s var(--ease-out),
			border-color 0.14s var(--ease-out),
			transform 0.14s var(--ease-out);
	}

	.expand-btn:hover {
		color: var(--text-primary);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.empty-state {
		padding: 44px 16px;
		text-align: center;
		font-size: 13px;
		color: var(--text-muted);
	}

	@keyframes tooltipIn {
		from {
			opacity: 0;
			transform: translateY(3px) scale(0.98);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	@keyframes listFadeIn {
		from {
			opacity: 0;
			transform: translateY(5px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.kuro-tooltip,
		.breakdown-list {
			animation: none;
		}
	}
</style>
