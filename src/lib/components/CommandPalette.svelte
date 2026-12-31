<script lang="ts">
	// src/lib/components/CommandPalette.svelte
	import { tick } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { games, getGameIconUrl, librarySummary } from '$lib/stores/Games.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import {
		commandPaletteOpen,
		searchQuery,
		searchDraft,
		achievementJumpIntent
	} from '$lib/stores/ui.js';
	import { i18n } from '$lib/stores/i18n.js';

	type PaletteItem = {
		kind: 'game' | 'achievement';
		gameId: string;
		title: string;
		subtitle: string;
		query: string;
		iconUrl: string;
		achievementKey?: string;
		pct?: number;
	};

	let inputEl = $state<HTMLInputElement | null>(null);
	let resultsEl = $state<HTMLDivElement | null>(null);
	let activeIndex = $state(0);
	let failedIcons = new SvelteSet<string>();

	let normalizedQuery = $derived($searchDraft.trim().toLowerCase());
	let hasQuery = $derived(normalizedQuery.length > 0);

	let achievementCandidates = $derived.by(() => {
		if (!$commandPaletteOpen || !hasQuery) return [];
		return $games.flatMap((g) =>
			(g.achievements ?? []).map((a) => ({
				gameId: g.id,
				title: a.name || a.key,
				subtitle: `${g.name || g.id}${a.desc ? ` · ${a.desc.slice(0, 64)}` : ''}`,
				query: a.name || a.key,
				iconUrl: a.icon || getGameIconUrl(g),
				achievementKey: a.key,
				haystack: `${a.name || ''} ${a.desc || ''} ${g.name || ''}`.toLowerCase()
			}))
		);
	});

	let results = $derived.by((): PaletteItem[] => {
		if (!$commandPaletteOpen) return [];
		const statsById = $librarySummary.statsById;
		if (!hasQuery) {
			return $librarySummary.recentlyPlayed.slice(0, 6).map((g) => {
				const stats = statsById.get(g.id);
				return {
					kind: 'game',
					gameId: g.id,
					title: g.name || g.id,
					subtitle: `${stats?.unlockedBase ?? 0}/${stats?.totalBase ?? 0}`,
					query: g.name || g.id,
					iconUrl: getGameIconUrl(g),
					pct: Math.round(stats?.progress.platinumPct ?? 0)
				};
			});
		}

		const items: PaletteItem[] = $games
			.filter((g) => `${g.name || ''} ${g.id}`.toLowerCase().includes(normalizedQuery))
			.slice(0, 5)
			.map((g) => {
				const stats = statsById.get(g.id);
				return {
					kind: 'game',
					gameId: g.id,
					title: g.name || g.id,
					subtitle: $i18n.t('topbar.gameSubtitle', { id: g.id }),
					query: g.name || g.id,
					iconUrl: getGameIconUrl(g),
					pct: Math.round(stats?.progress.platinumPct ?? 0)
				};
			});

		if (items.length < 12) {
			for (const c of achievementCandidates) {
				if (!c.haystack.includes(normalizedQuery)) continue;
				items.push({
					kind: 'achievement',
					gameId: c.gameId,
					title: c.title,
					subtitle: c.subtitle,
					query: c.query,
					iconUrl: c.iconUrl,
					achievementKey: c.achievementKey
				});
				if (items.length >= 12) break;
			}
		}

		return items;
	});

	$effect(() => {
		if ($commandPaletteOpen) {
			activeIndex = 0;
			void tick().then(() => {
				inputEl?.focus();
				inputEl?.select();
			});
		}
	});

	$effect(() => {
		void results.length;
		if (activeIndex >= results.length) activeIndex = Math.max(0, results.length - 1);
	});

	function close() {
		commandPaletteOpen.set(false);
		searchDraft.set('');
	}

	function selectItem(item: PaletteItem) {
		if (item.kind === 'game') {
			searchQuery.set('');
			achievementJumpIntent.set(null);
		} else {
			searchQuery.set(item.query);
			achievementJumpIntent.set({
				gameId: item.gameId,
				achievementKey: item.achievementKey ?? item.query,
				token: Date.now()
			});
		}
		selectedGameId.set(item.gameId);
		close();
		void goto(resolve('/(app)/games/[id]', { id: item.gameId }));
	}

	function scrollActiveIntoView() {
		void tick().then(() => {
			resultsEl?.querySelector<HTMLElement>('.palette-item.active')?.scrollIntoView({
				block: 'nearest'
			});
		});
	}

	function handleInputKeydown(e: KeyboardEvent) {
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			if (results.length > 0) {
				activeIndex = (activeIndex + 1) % results.length;
				scrollActiveIntoView();
			}
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			if (results.length > 0) {
				activeIndex = (activeIndex - 1 + results.length) % results.length;
				scrollActiveIntoView();
			}
		} else if (e.key === 'Enter') {
			e.preventDefault();
			if (results[activeIndex]) selectItem(results[activeIndex]);
		} else if (e.key === 'Escape') {
			e.preventDefault();
			close();
		}
	}
</script>

{#if $commandPaletteOpen}
	<div class="palette-overlay">
		<button
			type="button"
			class="palette-backdrop"
			aria-label={$i18n.t('button.close')}
			onclick={close}
		></button>
		<div
			class="palette-dialog"
			role="dialog"
			aria-modal="true"
			aria-label={$i18n.t('command.title')}
		>
			<div class="palette-input-row">
				<svg
					width="17"
					height="17"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					aria-hidden="true"
				>
					<circle cx="11" cy="11" r="8" />
					<line x1="21" y1="21" x2="16.65" y2="16.65" />
				</svg>
				<input
					bind:this={inputEl}
					type="text"
					class="palette-input"
					role="combobox"
					aria-autocomplete="list"
					aria-expanded="true"
					aria-controls="command-palette-results"
					aria-activedescendant={results[activeIndex] ? `palette-option-${activeIndex}` : undefined}
					placeholder={$i18n.t('command.placeholder')}
					bind:value={$searchDraft}
					onkeydown={handleInputKeydown}
				/>
				<kbd class="esc-hint">ESC</kbd>
			</div>

			<div
				id="command-palette-results"
				bind:this={resultsEl}
				class="palette-results"
				role="listbox"
			>
				{#if !normalizedQuery && results.length > 0}
					<div class="palette-section-label">{$i18n.t('command.recentGames')}</div>
				{/if}

				{#if results.length === 0}
					<div class="palette-empty">{$i18n.t('topbar.noSuggestion')}</div>
				{:else}
					{#each results as item, idx (`${item.kind}:${item.gameId}:${item.achievementKey ?? item.title}:${idx}`)}
						<button
							id="palette-option-{idx}"
							type="button"
							role="option"
							aria-selected={activeIndex === idx}
							class="palette-item"
							class:active={activeIndex === idx}
							onmouseenter={() => (activeIndex = idx)}
							onclick={() => selectItem(item)}
						>
							<div class="item-thumb" class:is-game={item.kind === 'game'}>
								{#if item.iconUrl && !failedIcons.has(item.iconUrl)}
									<img
										src={item.iconUrl}
										alt=""
										onerror={() => {
											failedIcons.add(item.iconUrl);
										}}
									/>
								{:else if item.kind === 'game'}
									<svg
										width="16"
										height="16"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="1.8"
										stroke-linecap="round"
										stroke-linejoin="round"
										aria-hidden="true"
									>
										<rect x="2" y="6" width="20" height="12" rx="3" />
										<line x1="6" y1="12" x2="10" y2="12" />
										<line x1="8" y1="10" x2="8" y2="14" />
										<circle cx="15" cy="11" r="0.8" fill="currentColor" />
										<circle cx="17.5" cy="13" r="0.8" fill="currentColor" />
									</svg>
								{:else}
									<svg
										width="15"
										height="15"
										viewBox="0 0 24 24"
										fill="none"
										stroke="currentColor"
										stroke-width="1.8"
										stroke-linecap="round"
										stroke-linejoin="round"
										aria-hidden="true"
									>
										<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
										<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
										<path d="M4 22h16" />
										<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
									</svg>
								{/if}
							</div>
							<div class="item-copy">
								<span class="item-title">{item.title}</span>
								<span class="item-sub">{item.subtitle}</span>
							</div>
							{#if item.pct !== undefined}
								<span class="item-pct tabular-nums" class:is-gold={item.pct >= 100}>
									{item.pct}%
								</span>
							{:else}
								<span class="item-kind">{$i18n.t('topbar.kind.achievement')}</span>
							{/if}
						</button>
					{/each}
				{/if}
			</div>
		</div>
	</div>
{/if}

<style>
	.palette-overlay {
		position: fixed;
		inset: 0;
		z-index: 1300;
		background: rgba(0, 0, 0, 0.66);
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
		display: flex;
		align-items: flex-start;
		justify-content: center;
		padding: min(14vh, 110px) 20px 24px;
		animation: palette-fade-in var(--dur-fast) var(--ease-out) backwards;
	}

	:global([data-theme='light']) .palette-overlay {
		background: rgba(24, 24, 27, 0.42);
	}

	.palette-backdrop {
		position: absolute;
		inset: 0;
		border: 0;
		background: transparent;
		cursor: default;
	}

	.palette-dialog {
		position: relative;
		z-index: 1;
		width: min(600px, 100%);
		max-height: calc(100vh - min(14vh, 110px) - 44px);
		background: var(--bg-surface);
		border: 1px solid var(--border-hover);
		border-radius: 18px;
		box-shadow: var(--shadow-modal);
		overflow: hidden;
		display: flex;
		flex-direction: column;
		transform-origin: top center;
		animation: palette-spring-in var(--dur-med) var(--ease-spring) backwards;
	}

	.palette-input-row {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 16px 18px;
		border-bottom: 1px solid var(--border-subtle);
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.palette-input {
		flex: 1;
		min-width: 0;
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: 15px;
		outline: none;
	}

	.palette-input::placeholder {
		color: var(--text-muted);
	}

	.esc-hint {
		font-family: inherit;
		font-size: 10px;
		font-weight: 600;
		padding: 3px 7px;
		border-radius: 6px;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.palette-results {
		padding: 8px;
		flex: 1;
		min-height: 0;
		max-height: min(420px, 56vh);
		overflow-y: auto;
		overflow-x: hidden;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.palette-section-label {
		padding: 6px 10px;
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
		text-transform: uppercase;
		letter-spacing: 0.06em;
	}

	.palette-item {
		width: 100%;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 9px 10px 9px 12px;
		border-radius: 11px;
		border: none;
		background: transparent;
		color: var(--text-primary);
		text-align: left;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.palette-item.active {
		background: var(--bg-surface-elevated);
		box-shadow: inset 3px 0 0 var(--accent);
	}

	.palette-item:focus-visible {
		outline-offset: -2px;
	}

	.item-thumb {
		width: 36px;
		height: 36px;
		border-radius: 8px;
		overflow: hidden;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.item-thumb.is-game {
		width: 48px;
		height: 32px;
	}

	.item-thumb img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.item-copy {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.item-title {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.item-sub {
		font-size: 11.5px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.item-pct {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.item-pct.is-gold {
		color: var(--gold-bright);
	}

	:global([data-theme='light']) .item-pct.is-gold {
		color: var(--gold);
	}

	.item-kind {
		font-size: 11px;
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.palette-empty {
		padding: 24px 12px;
		text-align: center;
		font-size: 13px;
		color: var(--text-muted);
	}

	@keyframes palette-fade-in {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes palette-spring-in {
		from {
			opacity: 0;
			transform: scale(0.96) translateY(-10px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.palette-overlay,
		.palette-dialog {
			animation: none;
		}

		.palette-item {
			transition: none;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.palette-overlay {
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
			background: rgba(0, 0, 0, 0.82);
		}

		:global([data-theme='light']) .palette-overlay {
			background: rgba(24, 24, 27, 0.62);
		}
	}
</style>
