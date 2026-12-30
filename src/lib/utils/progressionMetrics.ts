// src/lib/utils/progressionMetrics.ts
import { computeRemainingCompletionistHours } from './achievementHelpers.js';
import type {
	Achievement,
	AchievementGroup,
	AchievementSetSection,
	Game,
	GameComputedStats,
	GameProgressSummary,
	HltbData
} from '../stores/Games.js';

export type ActivityTimeframe = 'all' | '1y' | '6m' | '1m' | '1w';

export interface DayAchievementBucket {
	count: number;
	achievements: Array<Achievement & { gameName: string }>;
}

export interface HeatmapCell {
	date: Date;
	key: string;
	count: number;
	level: 0 | 1 | 2 | 3 | 4;
	achievements: Array<Achievement & { gameName: string }>;
	isFuture: boolean;
}

export interface HeatmapData {
	grid: HeatmapCell[][];
	totalInGrid: number;
}

export interface CumulativePointsResult {
	points: Array<{ x: number; y: number }>;
	gained: number;
}

export interface ShowcaseAchievementItem {
	game: Game;
	ach: Achievement;
	achKey: string;
	rarityValue: number;
}

export type EasyAchievementItem = Achievement & {
	gameId: string;
	gameName: string;
};

export interface RouletteGameCandidate {
	id: string;
	kind: 'game';
	game: Game;
	unlockedCount: number;
	totalCount: number;
	pct: number;
	remainingHours: number | null;
}

export interface RouletteAchievementCandidate {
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
}

export type RouletteCandidate = RouletteGameCandidate | RouletteAchievementCandidate;

export interface RoulettePools {
	gameCandidates: RouletteGameCandidate[];
	achievementCandidates: RouletteAchievementCandidate[];
}

export function filterPublicGroups(groups?: AchievementGroup[]): AchievementGroup[] {
	if (!groups || groups.length === 0) return [];
	return groups
		.filter((g) => !g.developeronly && g.ispublic !== false)
		.sort((a, b) => {
			const orderDiff = (a.order ?? 0) - (b.order ?? 0);
			if (orderDiff !== 0) return orderDiff;
			return (a.groupid ?? 0) - (b.groupid ?? 0);
		});
}

function resolveBaseGroupTitle(group: AchievementGroup, baseGameLabel: string): string {
	const trimmed = group.localized_name?.trim() ?? '';
	if (!trimmed) return baseGameLabel;
	const lower = trimmed.toLowerCase();
	if (lower === 'base game' || lower === 'jeu de base' || lower === baseGameLabel.toLowerCase()) {
		return baseGameLabel;
	}
	return trimmed;
}

const UNDEFINED_GROUPS_KEY: object = Object.freeze({});
const progressCache = new WeakMap<
	Achievement[],
	WeakMap<object, Map<string, GameProgressSummary>>
>();

function computeGameProgressUncached(
	achievements: Achievement[],
	groups: AchievementGroup[] | undefined,
	baseGameLabel: string
): GameProgressSummary {
	const groupMap = new Map<number, AchievementGroup>();
	for (const g of groups ?? []) {
		groupMap.set(g.groupid, g);
	}

	const publicGroups = filterPublicGroups(groups);
	const publicGroupMap = new Map<number, AchievementGroup>();
	for (const g of publicGroups) {
		publicGroupMap.set(g.groupid, g);
	}

	const hasDlc = publicGroups.some((g) => (g.dlcappid ?? 0) !== 0);

	const defaultBaseSection: AchievementSetSection = {
		id: 'base-default',
		groupid: 0,
		title: baseGameLabel,
		isDlc: false,
		dlcappid: 0,
		archived: false,
		unlocked: 0,
		total: 0,
		pct: 0,
		achievements: []
	};

	const groupSections = new Map<number, AchievementSetSection>();
	for (const g of publicGroups) {
		const isDlc = (g.dlcappid ?? 0) !== 0;
		const title = isDlc
			? g.localized_name?.trim() || `DLC #${g.dlcappid}`
			: resolveBaseGroupTitle(g, baseGameLabel);
		groupSections.set(g.groupid, {
			id: `group-${g.groupid}`,
			groupid: g.groupid,
			title,
			isDlc,
			dlcappid: g.dlcappid ?? 0,
			archived: Boolean(g.archived),
			unlocked: 0,
			total: 0,
			pct: 0,
			achievements: []
		});
	}

	let unlockedBase = 0;
	let totalBase = 0;
	let unlockedAll = 0;
	let totalAll = 0;

	for (const ach of achievements) {
		const gid = ach.groupid ?? 0;
		const mappedGroup = groupMap.get(gid);
		if (
			gid !== 0 &&
			mappedGroup &&
			(mappedGroup.developeronly === true || mappedGroup.ispublic === false)
		) {
			continue;
		}

		const publicGroup = publicGroupMap.get(gid);
		const isDlc = Boolean(publicGroup && (publicGroup.dlcappid ?? 0) !== 0);
		const isArchived = Boolean(ach.archived || publicGroup?.archived);
		const targetSection = publicGroup
			? groupSections.get(publicGroup.groupid)!
			: defaultBaseSection;

		targetSection.achievements.push(ach);

		if (!(isArchived && !ach.unlocked)) {
			totalAll += 1;
			targetSection.total += 1;
			if (!isDlc) totalBase += 1;

			if (ach.unlocked) {
				unlockedAll += 1;
				targetSection.unlocked += 1;
				if (!isDlc) unlockedBase += 1;
			}
		}
	}

	const sections: AchievementSetSection[] = [];
	const finalizeSection = (section: AchievementSetSection): void => {
		if (section.achievements.length === 0) return;
		section.pct = section.total > 0 ? (section.unlocked / section.total) * 100 : 0;
		sections.push(section);
	};

	finalizeSection(defaultBaseSection);
	for (const g of publicGroups) {
		if ((g.dlcappid ?? 0) === 0) {
			finalizeSection(groupSections.get(g.groupid)!);
		}
	}
	for (const g of publicGroups) {
		if ((g.dlcappid ?? 0) !== 0) {
			finalizeSection(groupSections.get(g.groupid)!);
		}
	}

	const platinumPct = totalBase > 0 ? (unlockedBase / totalBase) * 100 : 0;
	const isPlatinum = totalBase > 0 && unlockedBase === totalBase;
	const globalPct = totalAll > 0 ? (unlockedAll / totalAll) * 100 : 0;

	return {
		unlockedBase,
		totalBase,
		platinumPct,
		isPlatinum,
		unlockedAll,
		totalAll,
		globalPct,
		hasDlc,
		sections
	};
}

/**
 * WeakMap-memoized computation of a game's base/DLC progress summary.
 * Keyed by `achievements` array ref -> `groups` array ref (or sentinel) -> `baseGameLabel`.
 */
export function computeGameProgress(
	achievements: Achievement[],
	groups?: AchievementGroup[],
	baseGameLabel = 'Base Game'
): GameProgressSummary {
	if (!Array.isArray(achievements)) {
		return computeGameProgressUncached([], groups, baseGameLabel);
	}

	let byGroup = progressCache.get(achievements);
	if (!byGroup) {
		byGroup = new WeakMap<object, Map<string, GameProgressSummary>>();
		progressCache.set(achievements, byGroup);
	}

	const groupKey = groups ?? UNDEFINED_GROUPS_KEY;
	let byLabel = byGroup.get(groupKey);
	if (!byLabel) {
		byLabel = new Map<string, GameProgressSummary>();
		byGroup.set(groupKey, byLabel);
	}

	const cached = byLabel.get(baseGameLabel);
	if (cached) return cached;

	const summary = computeGameProgressUncached(achievements, groups, baseGameLabel);
	byLabel.set(baseGameLabel, summary);
	return summary;
}

export function toLocalDateKey(date: Date): string {
	return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(
		date.getDate()
	).padStart(2, '0')}`;
}

function getProgressForGame(
	game: Game,
	statsById: Map<string, GameComputedStats>
): GameProgressSummary {
	return (
		statsById.get(game.id)?.progress ??
		computeGameProgress(game.achievements ?? [], game.achievement_groups)
	);
}

/**
 * Groups unlocked achievements by local `YYYY-MM-DD` date key, independent of
 * timeframe so switching heatmap range pills stays O(grid).
 */
export function buildDayAchievementMap(
	games: Game[],
	statsById: Map<string, GameComputedStats>
): Map<string, DayAchievementBucket> {
	const dayMap = new Map<string, DayAchievementBucket>();

	for (const game of games) {
		const progress = getProgressForGame(game, statsById);
		for (const section of progress.sections) {
			for (const ach of section.achievements) {
				if (!ach.unlocked || !ach.unlocked_time) continue;
				const d = new Date(ach.unlocked_time * 1000);
				if (Number.isNaN(d.getTime())) continue;
				const key = toLocalDateKey(d);
				let bucket = dayMap.get(key);
				if (!bucket) {
					bucket = { count: 0, achievements: [] };
					dayMap.set(key, bucket);
				}
				bucket.count += 1;
				bucket.achievements.push({ ...ach, gameName: game.name });
			}
		}
	}

	for (const bucket of dayMap.values()) {
		if (bucket.achievements.length > 1) {
			bucket.achievements.sort((a, b) => (b.unlocked_time ?? 0) - (a.unlocked_time ?? 0));
		}
	}

	return dayMap;
}

/** Builds a 52-week contribution heatmap grid ending on the anchored window week. */
export function buildHeatmapGrid(
	dayMap: Map<string, DayAchievementBucket>,
	timeframe: ActivityTimeframe,
	windowOffset: number,
	nowMs = Date.now()
): HeatmapData {
	const anchor = new Date(nowMs);

	if (timeframe === '1y') {
		anchor.setFullYear(anchor.getFullYear() - windowOffset);
	} else if (timeframe === '6m') {
		anchor.setMonth(anchor.getMonth() - windowOffset * 6);
	} else if (timeframe === '1m') {
		anchor.setMonth(anchor.getMonth() - windowOffset);
	} else if (timeframe === '1w') {
		anchor.setDate(anchor.getDate() - windowOffset * 7);
	}
	anchor.setHours(23, 59, 59, 999);

	const lastSunday = new Date(anchor.getTime());
	lastSunday.setDate(anchor.getDate() - anchor.getDay());

	const startDate = new Date(lastSunday.getTime());
	startDate.setDate(lastSunday.getDate() - 51 * 7);
	startDate.setHours(0, 0, 0, 0);

	const grid: HeatmapCell[][] = [];
	let totalInGrid = 0;

	for (let w = 0; w < 52; w++) {
		const col: HeatmapCell[] = [];
		for (let d = 0; d < 7; d++) {
			const date = new Date(startDate.getTime());
			date.setDate(startDate.getDate() + w * 7 + d);
			const key = toLocalDateKey(date);
			const dayData = dayMap.get(key);
			const isFuture = date.getTime() > nowMs;
			const count = isFuture ? 0 : (dayData?.count ?? 0);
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
				achievements: isFuture ? [] : (dayData?.achievements ?? []),
				isFuture
			});
		}
		grid.push(col);
	}

	return { grid, totalInGrid };
}

/** Builds cumulative achievement unlock points across all time or a bounded window. */
export function buildCumulativePoints(
	allUnlocked: ReadonlyArray<{ unlocked_time: number | null }>,
	timeframe: ActivityTimeframe,
	startSec: number,
	endSec: number,
	nowSec = Math.floor(Date.now() / 1000)
): CumulativePointsResult {
	const timestamps: number[] = [];
	for (const a of allUnlocked) {
		const ts = a.unlocked_time ?? 0;
		if (ts > 0) timestamps.push(ts);
	}
	if (timestamps.length === 0) {
		return { points: [], gained: 0 };
	}

	timestamps.sort((a, b) => a - b);

	const fullHistory: Array<{ x: number; y: number }> = new Array(timestamps.length);
	for (let i = 0; i < timestamps.length; i++) {
		fullHistory[i] = { x: timestamps[i], y: i + 1 };
	}
	const total = timestamps.length;

	if (timeframe === 'all') {
		if (fullHistory[fullHistory.length - 1].x < nowSec) {
			fullHistory.push({ x: nowSec, y: total });
		}
		return { points: fullHistory, gained: total };
	}

	let countAtStart = 0;
	const inWindow: Array<{ x: number; y: number }> = [];
	for (const pt of fullHistory) {
		if (pt.x < startSec) {
			countAtStart += 1;
		} else if (pt.x <= endSec) {
			inWindow.push(pt);
		} else {
			break;
		}
	}

	const endCount = inWindow.length > 0 ? inWindow[inWindow.length - 1].y : countAtStart;
	return {
		points: [{ x: startSec, y: countAtStart }, ...inWindow, { x: endSec, y: endCount }],
		gained: Math.max(0, endCount - countAtStart)
	};
}

function parseRarityValue(raw?: string | null): number {
	const n = parseFloat(raw ?? '');
	return Number.isFinite(n) && n > 0 ? n : 100;
}

/** Returns deduplicated unlocked achievements sorted rarest-first, then newest-first. */
export function buildUnlockedByRarity(
	games: Game[],
	statsById: Map<string, GameComputedStats>
): ShowcaseAchievementItem[] {
	const seen = new Set<string>();
	const items: ShowcaseAchievementItem[] = [];

	for (const game of games) {
		const progress = getProgressForGame(game, statsById);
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
}

/** Returns the easiest locked, non-archived achievements ordered by global completion rate desc. */
export function buildEasyAchievements(
	games: Game[],
	statsById: Map<string, GameComputedStats>,
	limit = 10
): EasyAchievementItem[] {
	if (limit <= 0) return [];
	const locked: EasyAchievementItem[] = [];

	for (const game of games) {
		const progress = getProgressForGame(game, statsById);
		for (const section of progress.sections) {
			if (section.archived) continue;
			for (const ach of section.achievements) {
				if (ach.unlocked || ach.archived) continue;
				locked.push({ ...ach, gameId: game.id, gameName: game.name });
			}
		}
	}

	return locked
		.sort(
			(a, b) =>
				(parseFloat(b.completionpercentage) || 0) - (parseFloat(a.completionpercentage) || 0)
		)
		.slice(0, limit);
}

/** Builds game and achievement candidate pools for the Objectives roulette picker. */
export function buildRoulettePools(
	games: Game[],
	statsById: Map<string, GameComputedStats>,
	hltbMap: Record<string, HltbData>
): RoulettePools {
	const startedGames: RouletteGameCandidate[] = [];
	const unstartedGames: RouletteGameCandidate[] = [];
	const primaryAchievements: RouletteAchievementCandidate[] = [];
	const startedFallbackAchievements: RouletteAchievementCandidate[] = [];
	const bestPerIncompleteGame = new Map<string, RouletteAchievementCandidate>();
	const seenAchievementIds = new Set<string>();

	for (const game of games) {
		const progress = getProgressForGame(game, statsById);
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
				if (seenAchievementIds.has(candidateId)) continue;
				seenAchievementIds.add(candidateId);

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
						completionPct > 0 ? Number(completionPct.toFixed(1)) : Math.round(progress.platinumPct)
				};

				if (isStarted) {
					startedFallbackAchievements.push(fallbackCandidate);
				}

				const existingBest = bestPerIncompleteGame.get(game.id);
				if (!existingBest || fallbackCandidate.completionPct > existingBest.completionPct) {
					bestPerIncompleteGame.set(game.id, fallbackCandidate);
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
		achievementCandidates = Array.from(bestPerIncompleteGame.values())
			.sort((a, b) => b.completionPct - a.completionPct)
			.slice(0, 12);
	}

	return { gameCandidates, achievementCandidates };
}
