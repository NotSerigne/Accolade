<script lang="ts">
	// src/lib/components/CommandPalette.svelte
	import { onMount, tick } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { games, getGameIconUrl, computeGameProgress } from '$lib/stores/Games.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import {
		commandPaletteOpen,
		searchQuery,
		searchDraft,
		achievementJumpIntent,
		settingsOpen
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
	let activeIndex = $state(0);

	let normalizedQuery = $derived($searchDraft.trim().toLowerCase());

	let achievementCandidates = $derived.by(() =>
		$games.flatMap((g) =>
			(g.achievements ?? []).map((a) => ({
				gameId: g.id,
				title: a.name || a.key,
				subtitle: `${g.name || g.id}${a.desc ? ` · ${a.desc.slice(0, 64)}` : ''}`,
				query: a.name || a.key,
				iconUrl: a.icon || getGameIconUrl(g),
				achievementKey: a.key,
				haystack: `${a.name || ''} ${a.desc || ''} ${g.name || ''}`.toLowerCase()
			}))
		)
	);

	let results = $derived.by((): PaletteItem[] => {
		if (!normalizedQuery) {
			return [...$games]
				.sort((a, b) => {
					const lastA = Math.max(...(a.achievements ?? []).map((x) => x.unlocked_time ?? 0), 0);
					const lastB = Math.max(...(b.achievements ?? []).map((x) => x.unlocked_time ?? 0), 0);
					return lastB - lastA;
				})
				.slice(0, 6)
				.map((g) => {
					const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
					return {
						kind: 'game',
						gameId: g.id,
						title: g.name || g.id,
						subtitle: `${progress.unlockedBase}/${progress.totalBase}`,
						query: g.name || g.id,
						iconUrl: getGameIconUrl(g),
						pct: Math.round(progress.platinumPct)
					};
				});
		}

		const items: PaletteItem[] = $games
			.filter((g) => `${g.name || ''} ${g.id}`.toLowerCase().includes(normalizedQuery))
			.slice(0, 5)
			.map((g) => {
				const progress = computeGameProgress(g.achievements ?? [], g.achievement_groups);
				return {
					kind: 'game',
					gameId: g.id,
					title: g.name || g.id,
					subtitle: $i18n.t('topbar.gameSubtitle', { id: g.id }),
					query: g.name || g.id,
					iconUrl: getGameIconUrl(g),
					pct: Math.round(progress.platinumPct)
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

	function handleInputKeydown(e: KeyboardEvent) {
		if (e.key === 'ArrowDown') {
			e.preventDefault();
			if (results.length > 0) activeIndex = (activeIndex + 1) % results.length;
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			if (results.length > 0) activeIndex = (activeIndex - 1 + results.length) % results.length;
		} else if (e.key === 'Enter') {
			e.preventDefault();
			if (results[activeIndex]) selectItem(results[activeIndex]);
		} else if (e.key === 'Escape') {
			e.preventDefault();
			close();
		}
	}

	onMount(() => {
		const onKey = (e: KeyboardEvent) => {
			if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
				e.preventDefault();
				if ($settingsOpen) return;
				commandPaletteOpen.update((v) => !v);
			}
		};
		window.addEventListener('keydown', onKey);
		return () => window.removeEventListener('keydown', onKey);
	});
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
					placeholder={$i18n.t('command.placeholder')}
					bind:value={$searchDraft}
					onkeydown={handleInputKeydown}
				/>
				<kbd class="esc-hint">ESC</kbd>
			</div>

			<div class="palette-results" role="listbox">
				{#if !normalizedQuery && results.length > 0}
					<div class="palette-section-label">{$i18n.t('command.recentGames')}</div>
				{/if}

				{#if results.length === 0}
					<div class="palette-empty">{$i18n.t('topbar.noSuggestion')}</div>
				{:else}
					{#each results as item, idx (`${item.kind}:${item.gameId}:${item.achievementKey ?? item.title}:${idx}`)}
						<button
							type="button"
							role="option"
							aria-selected={activeIndex === idx}
							class="palette-item"
							class:active={activeIndex === idx}
							onmouseenter={() => (activeIndex = idx)}
							onclick={() => selectItem(item)}
						>
							<div class="item-thumb" class:is-game={item.kind === 'game'}>
								{#if item.iconUrl}
									<img
										src={item.iconUrl}
										alt=""
										onerror={(e) => {
											(e.currentTarget as HTMLImageElement).style.display = 'none';
										}}
									/>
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
	}

	.palette-input {
		flex: 1;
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
		font-size: 10px;
		font-weight: 600;
		padding: 3px 7px;
		border-radius: 6px;
		background: var(--bg-floating-solid);
		color: var(--text-muted);
	}

	.palette-results {
		padding: 8px;
		max-height: min(420px, 56vh);
		overflow-y: auto;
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
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 9px 10px;
		border-radius: 11px;
		border: none;
		background: transparent;
		color: var(--text-primary);
		text-align: left;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.palette-item.active {
		background: var(--bg-surface-elevated);
		transform: translateX(3px);
		box-shadow: inset 2px 0 0 var(--accent);
	}

	.item-thumb {
		width: 36px;
		height: 36px;
		border-radius: 8px;
		overflow: hidden;
		background: var(--bg-floating-solid);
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

		.palette-item.active {
			transform: none;
		}
	}
</style>
