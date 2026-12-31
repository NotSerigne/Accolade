import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import {
	formatShortDate,
	formatMediumDate,
	formatDateTime,
	formatMediumDateTime,
	formatTime,
	formatWeekdayDate
} from './dateFormat.js';
import {
	computeGameProgress,
	toLocalDateKey,
	buildDayAchievementMap,
	buildHeatmapGrid,
	buildCumulativePoints,
	buildUnlockedByRarity,
	buildEasyAchievements,
	buildRoulettePools
} from './progressionMetrics.js';
import type {
	Achievement,
	AchievementGroup,
	Game,
	GameComputedStats,
	HltbData
} from '../stores/Games.js';

function makeAch(overrides: Partial<Achievement> = {}): Achievement {
	return {
		key: 'ACH_1',
		name: 'Achievement 1',
		unlocked: false,
		icon: '',
		icon_gray: '',
		unlocked_time: null,
		rarity: 'common',
		completionpercentage: '50',
		desc: '',
		...overrides
	};
}

function makeGame(overrides: Partial<Game> = {}): Game {
	return {
		name: 'Test Game',
		id: 'game-1',
		steam_id: 100,
		game_icon: '',
		steamgrid_icon_url: '',
		header_image_url: '',
		background_image_url: '',
		achievements_total: 0,
		achievements: [],
		path_buf: null,
		source: { type: 'Emulator', value: 'Steam' },
		genres: [],
		is_favorite: false,
		tags: [],
		playtime_seconds: 0,
		...overrides
	};
}

function makeStatsMap(games: Game[]): Map<string, GameComputedStats> {
	const map = new Map<string, GameComputedStats>();
	for (const g of games) {
		const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
		map.set(g.id, {
			progress,
			completionPct: progress.isPlatinum ? 100 : Math.round(progress.platinumPct),
			isPlatinum: progress.isPlatinum,
			unlockedAll: progress.unlockedAll,
			totalAll: progress.totalAll,
			unlockedBase: progress.unlockedBase,
			totalBase: progress.totalBase,
			unlockedDisplay: progress.totalBase > 0 ? progress.unlockedBase : progress.unlockedAll,
			totalDisplay: progress.totalBase > 0 ? progress.totalBase : progress.totalAll,
			lastUnlockedTs: 0,
			hasAnyUnlock: progress.unlockedAll > 0,
			searchText: g.name.toLowerCase()
		});
	}
	return map;
}

describe('computeGameProgress memoization', () => {
	it('returns cached summary reference for identical achievements, groups, and label', () => {
		const achs = [
			makeAch({ key: 'A', unlocked: true, groupid: 1 }),
			makeAch({ key: 'B', unlocked: false, groupid: 2 }),
			makeAch({ key: 'C', unlocked: false, archived: true }),
			makeAch({ key: 'D', unlocked: false, groupid: 99 })
		];
		const groups: AchievementGroup[] = [
			{
				groupid: 1,
				localized_name: 'Base Game',
				dlcappid: 0,
				archived: false,
				developeronly: false,
				ispublic: true,
				order: 0
			},
			{
				groupid: 2,
				localized_name: 'DLC Pack',
				dlcappid: 999,
				archived: false,
				developeronly: false,
				ispublic: true,
				order: 1
			},
			{
				groupid: 99,
				localized_name: 'Dev Only',
				dlcappid: 0,
				archived: false,
				developeronly: true,
				ispublic: false,
				order: 2
			}
		];

		const r1 = computeGameProgress(achs);
		const r2 = computeGameProgress(achs);
		assert.equal(r1, r2);

		const rFr = computeGameProgress(achs, undefined, 'Jeu de base');
		assert.notEqual(r1, rFr);
		assert.equal(rFr, computeGameProgress(achs, undefined, 'Jeu de base'));

		const rg1 = computeGameProgress(achs, groups);
		const rg2 = computeGameProgress(achs, groups);
		assert.equal(rg1, rg2);
		assert.equal(rg1.unlockedBase, 1);
		assert.equal(rg1.totalBase, 1);
		assert.equal(rg1.isPlatinum, true);
		assert.equal(rg1.unlockedAll, 1);
		assert.equal(rg1.totalAll, 2);
		assert.equal(rg1.hasDlc, true);

		const rgCopy = [...groups];
		const rg3 = computeGameProgress(achs, rgCopy);
		assert.notEqual(rg1, rg3);
		assert.deepEqual(rg1, rg3);
	});

	it('recomputes when a new achievements array ref is supplied', () => {
		const a1 = [makeAch({ key: 'A', unlocked: false })];
		const a2 = [makeAch({ key: 'A', unlocked: true })];

		const p1 = computeGameProgress(a1);
		const p2 = computeGameProgress(a2);
		assert.notEqual(p1, p2);
		assert.equal(p1.unlockedBase, 0);
		assert.equal(p2.unlockedBase, 1);
		assert.equal(p2.isPlatinum, true);
	});
});

describe('dateFormat helpers', () => {
	const sampleTs = 1735646400; // 2024-12-31T12:00:00Z
	const sampleDate = new Date(sampleTs * 1000);

	it('handles falsy and invalid values safely', () => {
		assert.equal(formatShortDate(null, 'en-GB'), '');
		assert.equal(formatShortDate(undefined, 'en-GB'), '');
		assert.equal(formatShortDate(0, 'en-GB'), '');
		assert.equal(formatShortDate(Number.NaN, 'en-GB'), '');

		assert.equal(formatMediumDate(null, 'en-GB'), '—');
		assert.equal(formatMediumDate(undefined, 'en-GB'), '—');
		assert.equal(formatMediumDate(0, 'en-GB'), '—');

		assert.equal(formatDateTime(null, 'en-GB'), '');
		assert.equal(formatDateTime(0, 'en-GB'), '');
		assert.equal(formatMediumDateTime(null, 'en-GB'), '');
		assert.equal(formatMediumDateTime(0, 'en-GB'), '');

		assert.equal(formatTime(new Date('invalid'), 'en-GB'), '');
		assert.equal(formatWeekdayDate(new Date('invalid'), 'en-GB'), '');
	});

	it('formats valid timestamps consistently with cached formatters', () => {
		const shortEn = formatShortDate(sampleTs, 'en-GB');
		assert.ok(shortEn.length > 0);
		assert.equal(shortEn, formatShortDate(sampleTs, 'en-GB'));

		const medEn = formatMediumDate(sampleTs, 'en-GB');
		assert.match(medEn, /2024/);
		assert.equal(medEn, formatMediumDate(sampleTs, 'en-GB'));

		const dtFr = formatDateTime(sampleTs, 'fr-FR');
		assert.match(dtFr, /2024/);
		assert.match(dtFr, /:/);

		const mdtEn = formatMediumDateTime(sampleTs, 'en-US');
		assert.match(mdtEn, /2024/);

		const timeFr = formatTime(sampleDate, 'fr-FR');
		assert.match(timeFr, /\d{2}:\d{2}/);

		const wdEn = formatWeekdayDate(sampleDate, 'en-GB');
		assert.match(wdEn, /31/);
	});
});

describe('progressionMetrics helpers', () => {
	it('builds day map and 52-week heatmap grid with levels and future masking', () => {
		const baseDay = new Date(2025, 5, 10, 12, 0, 0); // local noon
		const dayKey = toLocalDateKey(baseDay);
		const futureDay = new Date(2025, 5, 20, 12, 0, 0);
		const nowMs = new Date(2025, 5, 15, 12, 0, 0).getTime();

		const achs = [
			makeAch({ key: 'A1', unlocked: true, unlocked_time: Math.floor(baseDay.getTime() / 1000) }),
			makeAch({
				key: 'A2',
				unlocked: true,
				unlocked_time: Math.floor(baseDay.getTime() / 1000) + 10
			}),
			makeAch({
				key: 'A3',
				unlocked: true,
				unlocked_time: Math.floor(baseDay.getTime() / 1000) + 20
			}),
			makeAch({
				key: 'A4',
				unlocked: true,
				unlocked_time: Math.floor(baseDay.getTime() / 1000) + 30
			}),
			makeAch({
				key: 'FUT',
				unlocked: true,
				unlocked_time: Math.floor(futureDay.getTime() / 1000)
			}),
			makeAch({ key: 'LOCKED', unlocked: false, unlocked_time: null })
		];
		const game = makeGame({ id: 'g1', name: 'Heat Game', achievements: achs });
		const stats = makeStatsMap([game]);

		const dayMap = buildDayAchievementMap([game], stats);
		const bucket = dayMap.get(dayKey);
		assert.ok(bucket);
		assert.equal(bucket.count, 4);
		assert.equal(bucket.achievements[0].key, 'A4');
		assert.equal(bucket.achievements[0].gameName, 'Heat Game');

		const heatmap = buildHeatmapGrid(dayMap, '1y', 0, nowMs);
		assert.equal(heatmap.grid.length, 52);
		assert.equal(heatmap.grid[0].length, 7);
		assert.equal(heatmap.totalInGrid, 4);

		const cells = heatmap.grid.flat();
		const targetCell = cells.find((c) => c.key === dayKey);
		assert.ok(targetCell);
		assert.equal(targetCell.count, 4);
		assert.equal(targetCell.level, 3);

		const futureCell = cells.find((c) => c.key === toLocalDateKey(futureDay));
		if (futureCell) {
			assert.equal(futureCell.isFuture, true);
			assert.equal(futureCell.count, 0);
			assert.equal(futureCell.achievements.length, 0);
		}
	});

	it('builds cumulative points for empty, all-time, and bounded windows', () => {
		assert.deepEqual(buildCumulativePoints([], 'all', 0, 100, 200), { points: [], gained: 0 });

		const items = [{ unlocked_time: 300 }, { unlocked_time: 100 }, { unlocked_time: 200 }];
		const all = buildCumulativePoints(items, 'all', 0, 0, 500);
		assert.equal(all.gained, 3);
		assert.deepEqual(all.points, [
			{ x: 100, y: 1 },
			{ x: 200, y: 2 },
			{ x: 300, y: 3 },
			{ x: 500, y: 3 }
		]);

		const win = buildCumulativePoints(items, '1m', 150, 250, 500);
		assert.equal(win.gained, 1);
		assert.deepEqual(win.points, [
			{ x: 150, y: 1 },
			{ x: 200, y: 2 },
			{ x: 250, y: 2 }
		]);
	});

	it('builds rarity-sorted unlocked achievements, easy achievements, and roulette pools', () => {
		const g1 = makeGame({
			id: 'started',
			name: 'Started Game',
			playtime_seconds: 3600,
			achievements: [
				makeAch({
					key: 'RARE_1',
					name: 'Rare',
					unlocked: true,
					unlocked_time: 100,
					completionpercentage: '2.5'
				}),
				makeAch({
					key: 'rare_1',
					name: 'Rare Dup',
					unlocked: true,
					unlocked_time: 200,
					completionpercentage: '2.5'
				}),
				makeAch({
					key: 'MYTHIC_1',
					name: 'Mythic',
					unlocked: true,
					unlocked_time: 50,
					completionpercentage: '0.1'
				}),
				makeAch({
					key: 'EASY_LOCKED',
					name: 'Easy',
					unlocked: false,
					completionpercentage: '85'
				}),
				makeAch({
					key: 'PROG_LOCKED',
					name: 'Halfway',
					unlocked: false,
					completionpercentage: '5',
					progress: 6,
					max_progress: 10
				}),
				makeAch({
					key: 'ARCHIVED_LOCKED',
					name: 'Archived',
					unlocked: false,
					archived: true,
					completionpercentage: '99'
				})
			]
		});
		const g2 = makeGame({
			id: 'unstarted',
			name: 'Unstarted Game',
			achievements: [
				makeAch({
					key: 'U1',
					name: 'Hard Locked',
					unlocked: false,
					completionpercentage: '12'
				})
			]
		});
		const g3 = makeGame({
			id: 'done',
			name: 'Completed Game',
			achievements: [
				makeAch({
					key: 'D1',
					name: 'Done',
					unlocked: true,
					unlocked_time: 300,
					completionpercentage: '40'
				})
			]
		});

		const games = [g1, g2, g3];
		const stats = makeStatsMap(games);

		const rarityList = buildUnlockedByRarity(games, stats);
		assert.deepEqual(
			rarityList.map((i) => `${i.game.id}:${i.achKey}`),
			['started:MYTHIC_1', 'started:RARE_1', 'done:D1']
		);

		const easy = buildEasyAchievements(games, stats, 2);
		assert.deepEqual(
			easy.map((a) => a.key),
			['EASY_LOCKED', 'U1']
		);

		const hltbMap: Record<string, HltbData> = {
			started: {
				game_id: 'started',
				title: 'Started Game',
				main_hours: 5,
				main_extra_hours: 8,
				completionist_hours: 10,
				source: 'hltb',
				fetched_at: 1
			}
		};
		const pools = buildRoulettePools(games, stats, hltbMap);
		assert.equal(pools.gameCandidates.length, 1);
		assert.equal(pools.gameCandidates[0].game.id, 'started');
		assert.equal(pools.gameCandidates[0].remainingHours, 9);

		assert.deepEqual(
			pools.achievementCandidates.map((c) => `${c.achievement.key}:${c.reasonType}`),
			['EASY_LOCKED:accessible', 'PROG_LOCKED:progress']
		);
	});
});
