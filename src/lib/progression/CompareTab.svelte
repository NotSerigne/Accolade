<script lang="ts">
	// src/lib/progression/CompareTab.svelte
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { invoke } from '@tauri-apps/api/core';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import {
		games,
		getGameIconUrl,
		getRarityCssVar,
		getRarityTier7,
		type Game
	} from '$lib/stores/Games.js';
	import { steamUser, type SteamUser } from '$lib/stores/user.js';
	import { settings } from '$lib/stores/settings.js';
	import { calculateAdvancedStats } from '$lib/stores/selectedGame.js';
	import { i18n } from '$lib/stores/i18n.js';
	import BentoCard from '$lib/components/BentoCard.svelte';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';

	interface ProfileData {
		user?: SteamUser;
		games: Game[];
		stats?: {
			rarestAchievement: { name: string; pct: string } | null;
			maxAchievementsInDay: number;
			maxAchievementsInWeek: number;
			totalRemaining: number;
			totalUnlocked: number;
		};
	}

	interface FriendSteamProfileResponse {
		user: SteamUser;
		games: Game[];
	}

	interface RecentSteamFriend {
		steamid: string;
		personaname: string;
		avatarfull: string;
		lastComparedAt: number;
	}

	const RECENT_FRIENDS_STORAGE_KEY = 'accolade:compare-recent-friends:v1';
	const MAX_RECENT_FRIENDS = 8;
	const FALLBACK_AVATAR =
		'https://avatars.steamstatic.com/fef49e7fa7e1997310d705b2a6158ff8dc1cdfeb_full.jpg';

	let profile1 = $state<ProfileData | null>(null);
	let profile2 = $state<ProfileData | null>(null);
	let isDraggingOver = $state(false);
	let dragHoverSlot = $state<1 | 2 | null>(null);
	let slot1El = $state<HTMLElement | null>(null);
	let slot2El = $state<HTMLElement | null>(null);

	let compareMode = $state<'steam' | 'json'>('steam');
	let steamIdentifier = $state('');
	let isFetchingFriend = $state(false);
	let steamError = $state<string | null>(null);
	let recentFriends = $state<RecentSteamFriend[]>(loadRecentFriends());

	let modePills = $derived<FilterPillItem[]>([
		{ id: 'steam', label: $i18n.t('compare.tabSteam') },
		{ id: 'json', label: $i18n.t('compare.tabJson') }
	]);

	function loadRecentFriends(): RecentSteamFriend[] {
		if (typeof localStorage === 'undefined') return [];
		try {
			const raw = localStorage.getItem(RECENT_FRIENDS_STORAGE_KEY);
			if (!raw) return [];
			const parsed = JSON.parse(raw);
			if (!Array.isArray(parsed)) return [];
			return parsed
				.filter(
					(item): item is RecentSteamFriend =>
						Boolean(item) &&
						typeof item === 'object' &&
						typeof item.steamid === 'string' &&
						item.steamid.trim().length > 0 &&
						typeof item.personaname === 'string' &&
						typeof item.avatarfull === 'string'
				)
				.map((item) => ({
					steamid: item.steamid,
					personaname: item.personaname,
					avatarfull: item.avatarfull,
					lastComparedAt:
						typeof item.lastComparedAt === 'number' && Number.isFinite(item.lastComparedAt)
							? item.lastComparedAt
							: 0
				}))
				.slice(0, MAX_RECENT_FRIENDS);
		} catch {
			return [];
		}
	}

	function persistRecentFriends(list: RecentSteamFriend[]) {
		if (typeof localStorage === 'undefined') return;
		try {
			localStorage.setItem(RECENT_FRIENDS_STORAGE_KEY, JSON.stringify(list));
		} catch {
			// Ignore storage quota errors
		}
	}

	function saveRecentFriend(user: SteamUser) {
		const sid = user.steamid?.trim();
		if (!sid) return;
		const entry: RecentSteamFriend = {
			steamid: sid,
			personaname: user.personaname || sid,
			avatarfull: user.avatarfull || '',
			lastComparedAt: Date.now()
		};
		const next = [entry, ...recentFriends.filter((f) => f.steamid !== sid)].slice(
			0,
			MAX_RECENT_FRIENDS
		);
		recentFriends = next;
		persistRecentFriends(next);
	}

	function removeRecentFriend(steamid: string, e: MouseEvent) {
		e.stopPropagation();
		const next = recentFriends.filter((f) => f.steamid !== steamid);
		recentFriends = next;
		persistRecentFriends(next);
	}

	function mapSteamCompareError(err: unknown): string {
		const msg = typeof err === 'string' ? err : err instanceof Error ? err.message : String(err);
		const trimmed = msg.trim();
		if (trimmed.includes('PROFILE_PRIVATE')) {
			return $i18n.t('compare.errorPrivate');
		}
		if (trimmed.includes('VANITY_NOT_FOUND') || trimmed.includes('PROFILE_NOT_FOUND')) {
			return $i18n.t('compare.errorNotFound');
		}
		if (trimmed.includes('MISSING_API_KEY')) {
			return $i18n.t('compare.errorMissingApiKey');
		}
		if (trimmed.includes('INVALID_IDENTIFIER')) {
			return $i18n.t('compare.errorInvalidIdentifier');
		}
		return $i18n.t('compare.errorGeneric', { details: trimmed });
	}

	async function compareWithSteamFriend(targetIdentifier?: string) {
		const query = (targetIdentifier ?? steamIdentifier).trim();
		if (!query || isFetchingFriend) return;

		if (targetIdentifier !== undefined) {
			steamIdentifier = targetIdentifier;
		}

		isFetchingFriend = true;
		steamError = null;

		try {
			const res = await invoke<FriendSteamProfileResponse>('fetch_friend_steam_profile', {
				identifier: query,
				apiKey: $settings.steamApiKey || null,
				language: $settings.language || null
			});

			profile1 = {
				user: $steamUser ?? undefined,
				games: $games,
				stats: calculateAdvancedStats($games)
			};
			profile2 = {
				user: res.user,
				games: res.games,
				stats: calculateAdvancedStats(res.games)
			};

			saveRecentFriend(res.user);
		} catch (err) {
			steamError = mapSteamCompareError(err);
		} finally {
			isFetchingFriend = false;
		}
	}

	function parseJsonText(rawText: string): ProfileData | null {
		try {
			const data = JSON.parse(rawText);
			let profile: ProfileData;

			if (Array.isArray(data)) {
				profile = { games: data };
			} else if (data && Array.isArray(data.games)) {
				profile = data;
			} else {
				return null;
			}

			if (!profile.stats) {
				profile.stats = calculateAdvancedStats(profile.games);
			}

			return profile;
		} catch {
			return null;
		}
	}

	async function parseFile(file: File): Promise<ProfileData | null> {
		if (!file.name.toLowerCase().endsWith('.json')) return null;
		return new Promise((resolveFile) => {
			const reader = new FileReader();
			reader.onload = (e) => {
				resolveFile(parseJsonText((e.target?.result as string) || ''));
			};
			reader.readAsText(file);
		});
	}

	function assignProfile(data: ProfileData, targetSlot?: 1 | 2 | null) {
		if (targetSlot === 1) {
			profile1 = data;
		} else if (targetSlot === 2) {
			profile2 = data;
		} else if (!profile1) {
			profile1 = data;
		} else if (!profile2) {
			profile2 = data;
		} else {
			profile1 = profile2;
			profile2 = data;
		}
	}

	async function handleFiles(files: FileList | File[], targetSlot?: 1 | 2 | null) {
		const validFiles = Array.from(files).filter((f) => f.name.toLowerCase().endsWith('.json'));
		if (validFiles.length === 0) return;

		for (let i = 0; i < validFiles.length; i++) {
			const data = await parseFile(validFiles[i]);
			if (data) {
				assignProfile(data, validFiles.length === 1 ? targetSlot : null);
			}
		}
	}

	async function handleDroppedPaths(paths: string[], targetSlot?: 1 | 2 | null) {
		const jsonPaths = paths.filter((p) => p.toLowerCase().endsWith('.json'));
		if (jsonPaths.length === 0) return;

		for (let i = 0; i < jsonPaths.length; i++) {
			try {
				const raw = await invoke<string>('read_json_file', { path: jsonPaths[i] });
				const data = parseJsonText(raw);
				if (data) {
					assignProfile(data, jsonPaths.length === 1 ? targetSlot : null);
				}
			} catch (err) {
				console.error('[compare] Failed to read dropped JSON file:', err);
			}
		}
	}

	function detectSlotAtPosition(x: number, y: number): 1 | 2 | null {
		const scale = window.devicePixelRatio || 1;
		const candidates = [
			{ cx: x, cy: y },
			{ cx: x / scale, cy: y / scale }
		];

		for (const { cx, cy } of candidates) {
			if (slot1El) {
				const r1 = slot1El.getBoundingClientRect();
				if (cx >= r1.left && cx <= r1.right && cy >= r1.top && cy <= r1.bottom) return 1;
			}
			if (slot2El) {
				const r2 = slot2El.getBoundingClientRect();
				if (cx >= r2.left && cx <= r2.right && cy >= r2.top && cy <= r2.bottom) return 2;
			}
		}
		return null;
	}

	onMount(() => {
		let unlisten: (() => void) | null = null;
		let disposed = false;

		try {
			const win = getCurrentWindow();
			void win
				.onDragDropEvent((event) => {
					const payload = event.payload;
					if (payload.type === 'enter' || payload.type === 'over') {
						isDraggingOver = true;
						if ('position' in payload && payload.position) {
							dragHoverSlot = detectSlotAtPosition(payload.position.x, payload.position.y);
						}
					} else if (payload.type === 'leave') {
						isDraggingOver = false;
						dragHoverSlot = null;
					} else if (payload.type === 'drop') {
						const slot =
							'position' in payload && payload.position
								? detectSlotAtPosition(payload.position.x, payload.position.y)
								: dragHoverSlot;
						isDraggingOver = false;
						dragHoverSlot = null;
						if ('paths' in payload && payload.paths?.length) {
							void handleDroppedPaths(payload.paths, slot);
						}
					}
				})
				.then((fn) => {
					if (disposed) fn();
					else unlisten = fn;
				})
				.catch(() => {
					// Ignore outside Tauri runtime
				});
		} catch {
			// Ignore outside Tauri runtime
		}

		return () => {
			disposed = true;
			unlisten?.();
		};
	});

	let statsSummary = $derived.by(() => {
		if (!profile1 || !profile2) return null;

		const g1 = profile1.games;
		const g2 = profile2.games;

		const ids2 = new SvelteSet(g2.map((g) => g.id));
		const common = g1.filter((g) => ids2.has(g.id));

		const getCompPct = (list: Game[]) => {
			const total = list.reduce((acc, g) => acc + (g.achievements_total || 0), 0);
			const unlocked = list.reduce(
				(acc, g) => acc + (g.achievements?.filter((a) => a.unlocked).length || 0),
				0
			);
			return total > 0 ? Math.round((unlocked / total) * 100) : 0;
		};

		return {
			comp1: getCompPct(g1),
			comp2: getCompPct(g2),
			commonCount: common.length
		};
	});

	function getGameStats(p: ProfileData, gameId: string) {
		const g = p.games.find((x) => x.id === gameId);
		if (!g) return { pct: 0, unlocked: 0, total: 0 };
		const unlocked = g.achievements?.filter((a) => a.unlocked).length || 0;
		const total = g.achievements_total || g.achievements?.length || 0;
		return {
			pct: Math.round((unlocked / (total || 1)) * 100),
			unlocked,
			total
		};
	}

	let commonGames = $derived.by(() => {
		if (!profile1 || !profile2) return [];
		const ids2 = new SvelteSet(profile2.games.map((x) => x.id));
		return profile1.games.filter((g) => ids2.has(g.id));
	});

	let p1Name = $derived(profile1?.user?.personaname || $i18n.t('compare.defaultProfile1'));
	let p2Name = $derived(profile2?.user?.personaname || $i18n.t('compare.defaultProfile2'));

	function handleModeChange(id: string): void {
		if (id === 'steam' || id === 'json') {
			compareMode = id;
			if (id === 'steam') steamError = null;
		}
	}

	function reset() {
		profile1 = null;
		profile2 = null;
		steamError = null;
	}
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
	class="compare-tab"
	class:is-dragging={isDraggingOver}
	ondragover={(e) => {
		e.preventDefault();
		isDraggingOver = true;
	}}
	ondragleave={(e) => {
		if (e.currentTarget === e.target) {
			isDraggingOver = false;
			dragHoverSlot = null;
		}
	}}
	ondrop={(e) => {
		e.preventDefault();
		const slot = dragHoverSlot;
		isDraggingOver = false;
		dragHoverSlot = null;
		if (e.dataTransfer?.files?.length) {
			void handleFiles(e.dataTransfer.files, slot);
		}
	}}
>
	{#if isDraggingOver}
		<div class="drop-overlay">
			<div class="drop-overlay-box">
				<svg
					width="36"
					height="36"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="1.8"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
					<polyline points="7 10 12 15 17 10" />
					<line x1="12" y1="15" x2="12" y2="3" />
				</svg>
				<span>{$i18n.t('compare.dropOverlay')}</span>
			</div>
		</div>
	{/if}

	<div class="compare-controls">
		<div class="mode-switch">
			<FilterPills
				items={modePills}
				activeId={compareMode}
				onchange={handleModeChange}
				size="sm"
				ariaLabel={$i18n.t('compare.title')}
			/>
		</div>

		{#key compareMode}
			<div class="mode-panel">
				{#if compareMode === 'steam'}
					<form
						class="steam-form"
						onsubmit={(e) => {
							e.preventDefault();
							void compareWithSteamFriend();
						}}
					>
						<input
							type="text"
							class="steam-input"
							bind:value={steamIdentifier}
							placeholder={$i18n.t('compare.steamInputPlaceholder')}
							disabled={isFetchingFriend}
						/>
						<button
							type="submit"
							class="steam-submit-btn"
							disabled={isFetchingFriend || !steamIdentifier.trim()}
						>
							{#if isFetchingFriend}
								<span class="btn-spinner" aria-hidden="true"></span>
								<span>{$i18n.t('compare.steamComparing')}</span>
							{:else}
								<span>{$i18n.t('compare.steamCompareBtn')}</span>
							{/if}
						</button>
					</form>

					{#if steamError}
						<div class="steam-error" role="alert">
							<svg
								width="15"
								height="15"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2"
								stroke-linecap="round"
								stroke-linejoin="round"
								aria-hidden="true"
							>
								<circle cx="12" cy="12" r="10" />
								<line x1="12" y1="8" x2="12" y2="12" />
								<line x1="12" y1="16" x2="12.01" y2="16" />
							</svg>
							<span>{steamError}</span>
						</div>
					{/if}

					{#if recentFriends.length > 0}
						<div class="recent-friends">
							<span class="recent-label">{$i18n.t('compare.recentFriends')}</span>
							<div class="recent-list">
								{#each recentFriends as friend (friend.steamid)}
									<div class="friend-chip">
										<button
											type="button"
											class="friend-btn"
											disabled={isFetchingFriend}
											onclick={() => void compareWithSteamFriend(friend.steamid)}
										>
											<img
												src={friend.avatarfull || FALLBACK_AVATAR}
												alt=""
												class="friend-avatar"
												loading="lazy"
												decoding="async"
											/>
											<span class="friend-name">{friend.personaname}</span>
										</button>
										<button
											type="button"
											class="friend-remove"
											aria-label={$i18n.t('compare.removeRecentFriend')}
											title={$i18n.t('compare.removeRecentFriend')}
											disabled={isFetchingFriend}
											onclick={(e) => removeRecentFriend(friend.steamid, e)}
										>
											×
										</button>
									</div>
								{/each}
							</div>
						</div>
					{/if}
				{:else}
					<div class="json-controls">
						<label class="upload-trigger">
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
								<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
								<polyline points="17 8 12 3 7 8" />
								<line x1="12" y1="3" x2="12" y2="15" />
							</svg>
							<span>{$i18n.t('compare.selectProfiles')}</span>
							<input
								type="file"
								accept=".json"
								multiple
								class="hidden-file-input"
								onchange={(e) => {
									const input = e.currentTarget;
									if (input.files) void handleFiles(input.files);
									input.value = '';
								}}
							/>
						</label>
						<p class="drop-hint">{$i18n.t('compare.dropHint')}</p>
					</div>
				{/if}
			</div>
		{/key}
	</div>

	<div class="profiles-arena">
		<label
			class="profile-slot"
			class:is-loaded={Boolean(profile1)}
			class:is-drag-target={dragHoverSlot === 1}
			bind:this={slot1El}
			ondragover={(e) => {
				e.preventDefault();
				e.stopPropagation();
				isDraggingOver = true;
				dragHoverSlot = 1;
			}}
			ondrop={(e) => {
				e.preventDefault();
				e.stopPropagation();
				isDraggingOver = false;
				dragHoverSlot = null;
				if (e.dataTransfer?.files?.length) {
					void handleFiles(e.dataTransfer.files, 1);
				}
			}}
		>
			<input
				type="file"
				accept=".json"
				class="hidden-file-input"
				onchange={(e) => {
					const input = e.currentTarget;
					if (input.files) void handleFiles(input.files, 1);
					input.value = '';
				}}
			/>
			{#if profile1}
				<div class="profile-loaded">
					<img
						src={profile1.user?.avatarfull || FALLBACK_AVATAR}
						alt={$i18n.t('compare.avatarAlt')}
						class="profile-avatar"
					/>
					<div class="profile-meta">
						<div class="profile-name-row">
							<span class="player-dot p1" aria-hidden="true"></span>
							<span class="profile-name">{p1Name}</span>
						</div>
						<span class="profile-games tabular-nums">
							{$i18n.t('compare.gamesCount', { count: profile1.games.length })}
						</span>
					</div>
				</div>
			{:else}
				<div class="profile-placeholder">
					<div class="placeholder-icon" aria-hidden="true">
						<svg
							width="18"
							height="18"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.8"
							stroke-linecap="round"
							stroke-linejoin="round"
						>
							<path
								d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
							/>
						</svg>
					</div>
					<span class="placeholder-label">{$i18n.t('compare.profile1NotLoaded')}</span>
				</div>
			{/if}
		</label>

		<div class="vs-badge" aria-hidden="true">{$i18n.t('compare.vs')}</div>

		<label
			class="profile-slot"
			class:is-loaded={Boolean(profile2)}
			class:is-drag-target={dragHoverSlot === 2}
			bind:this={slot2El}
			ondragover={(e) => {
				e.preventDefault();
				e.stopPropagation();
				isDraggingOver = true;
				dragHoverSlot = 2;
			}}
			ondrop={(e) => {
				e.preventDefault();
				e.stopPropagation();
				isDraggingOver = false;
				dragHoverSlot = null;
				if (e.dataTransfer?.files?.length) {
					void handleFiles(e.dataTransfer.files, 2);
				}
			}}
		>
			<input
				type="file"
				accept=".json"
				class="hidden-file-input"
				onchange={(e) => {
					const input = e.currentTarget;
					if (input.files) void handleFiles(input.files, 2);
					input.value = '';
				}}
			/>
			{#if profile2}
				<div class="profile-loaded">
					<img
						src={profile2.user?.avatarfull || FALLBACK_AVATAR}
						alt={$i18n.t('compare.avatarAlt')}
						class="profile-avatar"
					/>
					<div class="profile-meta">
						<div class="profile-name-row">
							<span class="player-dot p2" aria-hidden="true"></span>
							<span class="profile-name">{p2Name}</span>
						</div>
						<span class="profile-games tabular-nums">
							{$i18n.t('compare.gamesCount', { count: profile2.games.length })}
						</span>
					</div>
				</div>
			{:else}
				<div class="profile-placeholder">
					<div class="placeholder-icon" aria-hidden="true">
						<svg
							width="18"
							height="18"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="1.8"
							stroke-linecap="round"
							stroke-linejoin="round"
						>
							<path
								d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"
							/>
						</svg>
					</div>
					<span class="placeholder-label">{$i18n.t('compare.profile2NotLoaded')}</span>
				</div>
			{/if}
		</label>
	</div>

	{#if profile1 && profile2}
		{@const s1 = profile1.stats}
		{@const s2 = profile2.stats}
		<div class="results-stack">
			<BentoCard padding="md">
				<div class="summary-ribbon">
					<div class="ribbon-metric">
						<span class="ribbon-label">{$i18n.t('compare.avgCompletion')}</span>
						<div class="ribbon-value tabular-nums">
							<span class:is-leader={(statsSummary?.comp1 ?? 0) >= (statsSummary?.comp2 ?? 0)}>
								{statsSummary?.comp1 ?? 0}%
							</span>
							<span class="vs-inline">{$i18n.t('compare.vsShort')}</span>
							<span class:is-leader={(statsSummary?.comp2 ?? 0) > (statsSummary?.comp1 ?? 0)}>
								{statsSummary?.comp2 ?? 0}%
							</span>
						</div>
					</div>

					<div class="ribbon-divider" aria-hidden="true"></div>

					<div class="ribbon-metric">
						<span class="ribbon-label">{$i18n.t('compare.commonGames')}</span>
						<div class="ribbon-value tabular-nums">
							<span class="is-leader">{statsSummary?.commonCount ?? 0}</span>
						</div>
					</div>

					<button type="button" class="reset-btn" onclick={reset}>
						{$i18n.t('compare.reset')}
					</button>
				</div>
			</BentoCard>

			<BentoCard title={$i18n.t('compare.statDuel')}>
				<div class="duel-grid">
					<div class="duel-cell">
						<span class="duel-label">{$i18n.t('compare.totalUnlocked')}</span>
						<div class="duel-values tabular-nums">
							<span
								class="duel-v1"
								class:is-leader={(s1?.totalUnlocked ?? 0) >= (s2?.totalUnlocked ?? 0)}
							>
								{s1?.totalUnlocked ?? '?'}
							</span>
							<span class="duel-vs">{$i18n.t('compare.vsShort')}</span>
							<span
								class="duel-v2"
								class:is-leader={(s2?.totalUnlocked ?? 0) > (s1?.totalUnlocked ?? 0)}
							>
								{s2?.totalUnlocked ?? '?'}
							</span>
						</div>
					</div>

					<div class="duel-cell">
						<span class="duel-label">{$i18n.t('compare.recordDay')}</span>
						<div class="duel-values tabular-nums">
							<span
								class="duel-v1"
								class:is-leader={(s1?.maxAchievementsInDay ?? 0) >= (s2?.maxAchievementsInDay ?? 0)}
							>
								{s1?.maxAchievementsInDay ?? '?'}
							</span>
							<span class="duel-vs">{$i18n.t('compare.vsShort')}</span>
							<span
								class="duel-v2"
								class:is-leader={(s2?.maxAchievementsInDay ?? 0) > (s1?.maxAchievementsInDay ?? 0)}
							>
								{s2?.maxAchievementsInDay ?? '?'}
							</span>
						</div>
					</div>

					<div class="duel-cell">
						<span class="duel-label">{$i18n.t('compare.recordWeek')}</span>
						<div class="duel-values tabular-nums">
							<span
								class="duel-v1"
								class:is-leader={(s1?.maxAchievementsInWeek ?? 0) >=
									(s2?.maxAchievementsInWeek ?? 0)}
							>
								{s1?.maxAchievementsInWeek ?? '?'}
							</span>
							<span class="duel-vs">{$i18n.t('compare.vsShort')}</span>
							<span
								class="duel-v2"
								class:is-leader={(s2?.maxAchievementsInWeek ?? 0) >
									(s1?.maxAchievementsInWeek ?? 0)}
							>
								{s2?.maxAchievementsInWeek ?? '?'}
							</span>
						</div>
					</div>

					<div class="duel-cell">
						<span class="duel-label">{$i18n.t('compare.remaining')}</span>
						<div class="duel-values tabular-nums">
							<span
								class="duel-v1"
								class:is-leader={(s1?.totalRemaining ?? 0) <= (s2?.totalRemaining ?? 0)}
							>
								{s1?.totalRemaining ?? '?'}
							</span>
							<span class="duel-vs">{$i18n.t('compare.vsShort')}</span>
							<span
								class="duel-v2"
								class:is-leader={(s2?.totalRemaining ?? 0) < (s1?.totalRemaining ?? 0)}
							>
								{s2?.totalRemaining ?? '?'}
							</span>
						</div>
					</div>

					<div class="duel-cell is-wide">
						<span class="duel-label">{$i18n.t('compare.rarestUnlocked')}</span>
						<div class="rarest-duel">
							<div class="rarest-side">
								<span class="player-dot p1" aria-hidden="true"></span>
								{#if s1?.rarestAchievement}
									<span class="rarest-name">{s1.rarestAchievement.name}</span>
									<span class="rarity-metric tabular-nums">
										<span
											class="rarity-dot"
											style:background={getRarityCssVar(getRarityTier7(s1.rarestAchievement.pct))}
											aria-hidden="true"
										></span>
										<span>{s1.rarestAchievement.pct}%</span>
									</span>
								{:else}
									<span class="rarest-na">{$i18n.t('compare.na')}</span>
								{/if}
							</div>

							<span class="rarest-sep">{$i18n.t('compare.against')}</span>

							<div class="rarest-side">
								<span class="player-dot p2" aria-hidden="true"></span>
								{#if s2?.rarestAchievement}
									<span class="rarest-name">{s2.rarestAchievement.name}</span>
									<span class="rarity-metric tabular-nums">
										<span
											class="rarity-dot"
											style:background={getRarityCssVar(getRarityTier7(s2.rarestAchievement.pct))}
											aria-hidden="true"
										></span>
										<span>{s2.rarestAchievement.pct}%</span>
									</span>
								{:else}
									<span class="rarest-na">{$i18n.t('compare.na')}</span>
								{/if}
							</div>
						</div>
					</div>
				</div>
			</BentoCard>

			{#if commonGames.length > 0}
				<BentoCard title={$i18n.t('compare.commonGamesComparison')}>
					{#snippet headerRight()}
						<div class="legend">
							<span class="legend-item">
								<span class="legend-swatch p1" aria-hidden="true"></span>
								<span class="legend-name">{p1Name}</span>
							</span>
							<span class="legend-item">
								<span class="legend-swatch p2" aria-hidden="true"></span>
								<span class="legend-name">{p2Name}</span>
							</span>
						</div>
					{/snippet}

					<div class="common-grid">
						{#each commonGames as game (game.id)}
							{@const g1 = getGameStats(profile1, game.id)}
							{@const g2 = getGameStats(profile2, game.id)}
							{@const commonIconUrl =
								getGameIconUrl(game) ||
								(game.steam_id
									? `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`
									: '')}
							<div class="common-card">
								<div class="common-head">
									{#if commonIconUrl}
										<img
											src={commonIconUrl}
											alt=""
											class="common-icon"
											loading="lazy"
											decoding="async"
											onerror={(e) => {
												const t = e.currentTarget as HTMLImageElement;
												if (game.steam_id && !t.src.includes('header.jpg')) {
													t.src = `https://cdn.cloudflare.steamstatic.com/steam/apps/${game.steam_id}/header.jpg`;
												} else {
													t.style.display = 'none';
												}
											}}
										/>
									{:else}
										<div class="common-icon common-icon-fallback" aria-hidden="true">
											<svg
												width="14"
												height="14"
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
									<span class="common-title">{game.name}</span>
								</div>

								<div class="bars-stack">
									<div class="bar-row">
										<div class="bar-track">
											<div class="bar-fill p1" style:width="{g1.pct}%"></div>
										</div>
										<div class="bar-meta tabular-nums">
											<span class="bar-fraction">{g1.unlocked}/{g1.total}</span>
											<span class="bar-pct is-p1">{g1.pct}%</span>
										</div>
									</div>

									<div class="bar-row">
										<div class="bar-track">
											<div class="bar-fill p2" style:width="{g2.pct}%"></div>
										</div>
										<div class="bar-meta tabular-nums">
											<span class="bar-fraction">{g2.unlocked}/{g2.total}</span>
											<span class="bar-pct">{g2.pct}%</span>
										</div>
									</div>
								</div>
							</div>
						{/each}
					</div>
				</BentoCard>
			{:else}
				<BentoCard>
					<p class="empty-copy">{$i18n.t('compare.noCommonGames')}</p>
				</BentoCard>
			{/if}
		</div>
	{:else}
		<BentoCard>
			<div class="empty-compare">
				<svg
					width="36"
					height="36"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="1.5"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<circle cx="12" cy="12" r="10" />
					<path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" />
					<path d="M2 12h20" />
				</svg>
				<p>{$i18n.t('compare.importTwoFiles')}</p>
			</div>
		</BentoCard>
	{/if}
</div>

<style>
	.compare-tab {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 20px;
		width: 100%;
		min-width: 0;
	}

	.hidden-file-input {
		display: none;
	}

	/* ── Fullscreen Drag Overlay ── */
	.drop-overlay {
		position: fixed;
		inset: 0;
		z-index: 900;
		background: rgba(12, 12, 12, 0.78);
		backdrop-filter: blur(8px);
		-webkit-backdrop-filter: blur(8px);
		display: flex;
		align-items: center;
		justify-content: center;
		pointer-events: none;
		animation: fadeIn 150ms var(--ease-out);
	}

	.drop-overlay-box {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 12px;
		padding: 32px 48px;
		border-radius: var(--radius-xl);
		border: 1px dashed var(--accent-border);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: 15px;
		font-weight: 600;
		box-shadow: var(--shadow-modal);
		animation: popIn 200ms var(--ease-spring);
	}

	/* ── Mode Switch & Input Controls ── */
	.compare-controls {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 14px;
	}

	.mode-switch {
		display: flex;
		justify-content: center;
		max-width: 100%;
	}

	.mode-panel {
		width: 100%;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 14px;
		animation: panelIn 200ms var(--ease-out);
	}

	.results-stack {
		display: flex;
		flex-direction: column;
		gap: 20px;
		min-width: 0;
		animation: panelIn 240ms var(--ease-out);
	}

	.steam-form {
		width: min(600px, 100%);
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.steam-input {
		flex: 1;
		min-width: 0;
		height: 40px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		outline: none;
		transition:
			border-color 0.16s var(--ease-out),
			background 0.16s var(--ease-out);
	}

	.steam-input::placeholder {
		color: var(--text-muted);
	}

	.steam-input:focus {
		border-color: var(--accent-border);
		background: var(--bg-surface-elevated);
	}

	.steam-submit-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 8px;
		height: 40px;
		padding: 0 20px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13px;
		font-weight: 600;
		white-space: nowrap;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			opacity 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.steam-submit-btn:hover:not(:disabled) {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.steam-submit-btn:disabled {
		opacity: 0.4;
		cursor: not-allowed;
	}

	.btn-spinner {
		width: 13px;
		height: 13px;
		border-radius: 50%;
		border: 2px solid color-mix(in srgb, var(--active-text) 28%, transparent);
		border-top-color: var(--active-text);
		animation: spin 0.75s linear infinite;
	}

	.steam-error {
		width: min(600px, 100%);
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 10px 14px;
		border-radius: var(--radius-md);
		background: color-mix(in srgb, var(--status-err) 10%, transparent);
		border: 1px solid color-mix(in srgb, var(--status-err) 28%, transparent);
		color: var(--status-err);
		font-size: 12.5px;
		font-weight: 500;
	}

	.recent-friends {
		width: min(760px, 100%);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
	}

	.recent-label {
		font-size: 11px;
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.recent-list {
		display: flex;
		flex-wrap: wrap;
		justify-content: center;
		gap: 8px;
	}

	.friend-chip {
		display: inline-flex;
		align-items: center;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		overflow: hidden;
		transition:
			border-color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.friend-chip:hover {
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
		transform: translateY(-1px);
	}

	.friend-btn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		padding: 4px 8px 4px 5px;
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: 12.5px;
		font-weight: 500;
		cursor: pointer;
	}

	.friend-btn:focus-visible,
	.friend-remove:focus-visible {
		outline-offset: -2px;
	}

	.friend-btn:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.friend-avatar {
		width: 22px;
		height: 22px;
		border-radius: 50%;
		object-fit: cover;
		background: var(--bg-surface-elevated);
	}

	.friend-name {
		max-width: 140px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.friend-remove {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 24px;
		height: 28px;
		padding: 0;
		border: none;
		border-left: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-muted);
		font-size: 14px;
		line-height: 1;
		cursor: pointer;
		transition:
			color 0.16s var(--ease-out),
			background 0.16s var(--ease-out);
	}

	.friend-remove:hover:not(:disabled) {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.json-controls {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
	}

	.upload-trigger {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 38px;
		padding: 0 18px;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13px;
		font-weight: 600;
		cursor: pointer;
		transition:
			opacity 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.upload-trigger:hover {
		opacity: 0.92;
		transform: translateY(-1px);
	}

	.drop-hint {
		margin: 0;
		font-size: 12px;
		color: var(--text-muted);
		text-align: center;
	}

	/* ── Side-by-side Profile Drop Zones ── */
	.profiles-arena {
		display: grid;
		grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
		align-items: center;
		gap: 16px;
	}

	.profile-slot {
		display: flex;
		align-items: center;
		justify-content: center;
		min-height: 92px;
		padding: 16px 20px;
		border-radius: var(--radius-lg);
		background: var(--bg-surface);
		border: 1px dashed var(--border-hover);
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			box-shadow 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.profile-slot:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--accent-border);
		transform: translateY(-2px);
	}

	.profile-slot.is-loaded {
		border-style: solid;
		border-color: var(--border-subtle);
		justify-content: flex-start;
	}

	.profile-slot.is-drag-target {
		border-style: solid;
		border-color: var(--accent);
		background: var(--accent-soft);
		box-shadow: 0 0 0 1px var(--accent-border);
	}

	.profile-loaded {
		display: flex;
		align-items: center;
		gap: 14px;
		min-width: 0;
		width: 100%;
	}

	.profile-avatar {
		width: 48px;
		height: 48px;
		border-radius: 50%;
		object-fit: cover;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		flex-shrink: 0;
	}

	.profile-meta {
		display: flex;
		flex-direction: column;
		gap: 3px;
		min-width: 0;
	}

	.profile-name-row {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}

	.profile-name {
		font-size: 15px;
		font-weight: 700;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.profile-games {
		font-size: 12px;
		color: var(--text-muted);
	}

	.profile-placeholder {
		display: flex;
		align-items: center;
		gap: 10px;
		color: var(--text-muted);
	}

	.placeholder-icon {
		width: 34px;
		height: 34px;
		border-radius: 50%;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.placeholder-label {
		font-size: 13px;
		font-weight: 500;
	}

	.vs-badge {
		width: 38px;
		height: 38px;
		border-radius: 50%;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 11px;
		font-weight: 800;
		letter-spacing: 0.06em;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.player-dot {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.player-dot.p1,
	.legend-swatch.p1 {
		background: var(--accent);
	}

	.player-dot.p2,
	.legend-swatch.p2 {
		background: var(--text-muted);
	}

	/* ── Summary Ribbon ── */
	.summary-ribbon {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 20px;
		flex-wrap: wrap;
	}

	.ribbon-metric {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.ribbon-label {
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.ribbon-value {
		display: flex;
		align-items: baseline;
		gap: 8px;
		font-size: 20px;
		font-weight: 700;
		letter-spacing: -0.02em;
		color: var(--text-secondary);
	}

	.ribbon-value .is-leader {
		color: var(--text-primary);
	}

	.vs-inline {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.ribbon-divider {
		width: 1px;
		height: 32px;
		background: var(--border-subtle);
	}

	.reset-btn {
		margin-left: auto;
		height: 34px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out),
			color 0.16s var(--ease-out),
			transform 0.16s var(--ease-out);
	}

	.reset-btn:hover {
		border-color: var(--border-hover);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	/* ── Stat Duel Grid ── */
	.duel-grid {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: 10px;
	}

	.duel-cell {
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 8px;
		min-width: 0;
		transition:
			border-color 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.duel-cell:hover {
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.duel-cell.is-wide {
		grid-column: 1 / -1;
	}

	.duel-label {
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.duel-values {
		display: flex;
		align-items: baseline;
		gap: 8px;
		flex-wrap: wrap;
	}

	.duel-v1,
	.duel-v2 {
		font-size: 18px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.duel-v1.is-leader,
	.duel-v2.is-leader {
		color: var(--text-primary);
		font-weight: 700;
	}

	.duel-vs {
		font-size: 11.5px;
		color: var(--text-muted);
	}

	.rarest-duel {
		display: flex;
		align-items: center;
		gap: 14px;
		flex-wrap: wrap;
	}

	.rarest-side {
		flex: 1;
		min-width: 200px;
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.rarest-name {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		min-width: 0;
	}

	.rarest-na {
		font-size: 13px;
		color: var(--text-muted);
	}

	.rarest-sep {
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-muted);
		flex-shrink: 0;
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
		margin-left: auto;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	/* ── Common Games Comparison ── */
	.legend {
		display: inline-flex;
		align-items: center;
		gap: 14px;
		flex-wrap: wrap;
	}

	.legend-item {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12px;
		color: var(--text-secondary);
	}

	.legend-swatch {
		width: 10px;
		height: 4px;
		border-radius: var(--radius-pill);
	}

	.legend-name {
		max-width: 120px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.common-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 10px;
	}

	.common-card {
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		min-width: 0;
		transition:
			border-color 0.16s var(--ease-out),
			background 0.16s var(--ease-out),
			transform 0.18s var(--ease-out);
	}

	.common-card:hover {
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
		transform: translateY(-2px);
	}

	.common-head {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}

	.common-icon {
		width: 30px;
		height: 30px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		background: var(--bg-surface-elevated);
		flex-shrink: 0;
	}

	.common-icon-fallback {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
	}

	.common-title {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.bars-stack {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.bar-row {
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.bar-track {
		flex: 1;
		height: 5px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 13%, transparent);
		overflow: hidden;
	}

	.bar-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		transition: width 0.35s var(--ease-out);
	}

	.bar-fill.p1 {
		background: var(--accent);
	}

	.bar-fill.p2 {
		background: var(--text-muted);
	}

	.bar-meta {
		display: flex;
		align-items: center;
		justify-content: flex-end;
		gap: 8px;
		min-width: 92px;
		white-space: nowrap;
		flex-shrink: 0;
	}

	.bar-fraction {
		font-size: 11.5px;
		color: var(--text-muted);
	}

	.bar-pct {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
		min-width: 34px;
		text-align: right;
	}

	.bar-pct.is-p1 {
		color: var(--text-primary);
	}

	/* ── Empty States ── */
	.empty-compare {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 12px;
		padding: 36px 16px;
		color: var(--text-muted);
		text-align: center;
	}

	.empty-compare p,
	.empty-copy {
		margin: 0;
		font-size: 13px;
		color: var(--text-muted);
		text-align: center;
	}

	@keyframes fadeIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes popIn {
		from {
			opacity: 0;
			transform: scale(0.95) translateY(6px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}

	@keyframes panelIn {
		from {
			opacity: 0;
			transform: translateY(6px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.drop-overlay {
			background: rgba(12, 12, 12, 0.94);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.drop-overlay,
		.drop-overlay-box,
		.mode-panel,
		.results-stack,
		.btn-spinner {
			animation: none;
		}
	}

	@media (max-width: 900px) {
		.duel-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}

		.common-grid {
			grid-template-columns: 1fr;
		}
	}

	@media (max-width: 720px) {
		.profiles-arena {
			grid-template-columns: 1fr;
			justify-items: stretch;
		}

		.vs-badge {
			margin: 0 auto;
		}

		.steam-form {
			flex-direction: column;
			align-items: stretch;
		}

		.ribbon-divider {
			display: none;
		}

		.reset-btn {
			margin-left: 0;
		}
	}
</style>
