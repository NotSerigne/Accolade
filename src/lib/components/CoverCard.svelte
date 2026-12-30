<script lang="ts">
	// src/lib/components/CoverCard.svelte
	import type { Game } from '$lib/stores/Games.js';
	import {
		customArtwork,
		getGameCoverCandidates,
		isArtworkUrlFailed,
		markArtworkUrlFailed
	} from '$lib/stores/customArtwork.js';

	interface Props {
		game: Game;
		pct: number;
		isPlatinum?: boolean;
		unlockedCount?: number;
		totalCount?: number;
		selected?: boolean;
		showMeta?: boolean;
		size?: 'carousel' | 'grid';
		eager?: boolean;
		onclick?: () => void;
		ondblclick?: () => void;
	}

	let {
		game,
		pct,
		isPlatinum = false,
		unlockedCount,
		totalCount,
		selected = false,
		showMeta = false,
		size = 'grid',
		eager = false,
		onclick,
		ondblclick
	}: Props = $props();

	let candidateIndex = $state(0);
	let candidates = $derived(
		getGameCoverCandidates(game, $customArtwork[game.id]).filter((u) => !isArtworkUrlFailed(u))
	);
	let currentSrc = $derived(candidates[candidateIndex] ?? '');
	let safePct = $derived(Math.min(100, Math.max(0, Number.isFinite(pct) ? pct : 0)));
	let completed = $derived(isPlatinum || safePct >= 100);

	$effect(() => {
		void candidates;
		candidateIndex = 0;
	});

	function getMonogram(title: string): string {
		const words = (title || 'G').trim().split(/\s+/).filter(Boolean);
		if (words.length >= 2) return `${words[0][0]}${words[1][0]}`.toUpperCase();
		return (words[0] || 'G').slice(0, 2).toUpperCase();
	}

	function handleError() {
		const failed = candidates[candidateIndex];
		if (failed) markArtworkUrlFailed(failed);
		let next = candidateIndex + 1;
		while (next < candidates.length && isArtworkUrlFailed(candidates[next])) {
			next += 1;
		}
		candidateIndex = next;
	}
</script>

<button
	type="button"
	class="cover-card"
	class:is-carousel={size === 'carousel'}
	class:is-selected={selected}
	class:is-completed={completed}
	{onclick}
	{ondblclick}
	title={game.name || game.id}
	aria-pressed={selected}
>
	<div class="cover-frame">
		{#if currentSrc}
			<img
				src={currentSrc}
				alt={game.name || game.id}
				loading={eager ? 'eager' : 'lazy'}
				decoding="async"
				onerror={handleError}
			/>
		{:else}
			<div class="cover-fallback" aria-hidden="true">
				<span class="cover-monogram">{getMonogram(game.name || game.id)}</span>
				<span class="cover-fallback-name">{game.name || game.id}</span>
			</div>
		{/if}

		{#if safePct > 0 || completed}
			<div class="cover-progress-track" aria-hidden="true">
				<div
					class="cover-progress-fill"
					class:is-gold={completed}
					style:width="{completed ? 100 : safePct}%"
				></div>
			</div>
		{/if}
	</div>

	{#if showMeta}
		<div class="cover-meta">
			<span class="cover-title">{game.name || game.id}</span>
			<span class="cover-sub tabular-nums" class:is-gold={completed}>
				{#if unlockedCount !== undefined && totalCount !== undefined && totalCount > 0}
					{unlockedCount}/{totalCount} · {Math.round(completed ? 100 : safePct)}%
				{:else}
					{Math.round(completed ? 100 : safePct)}%
				{/if}
			</span>
		</div>
	{/if}
</button>

<style>
	.cover-card {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 0;
		margin: 0;
		border: none;
		background: transparent;
		text-align: left;
		cursor: pointer;
		min-width: 0;
		width: 100%;
		transition: transform 0.22s var(--ease-out);
	}

	.cover-card:not(.is-carousel) {
		content-visibility: auto;
		contain-intrinsic-size: 150px 260px;
	}

	.cover-card.is-carousel {
		width: var(--carousel-card-width, 144px);
		flex-shrink: 0;
	}

	.cover-frame {
		position: relative;
		width: 100%;
		aspect-ratio: 2 / 3;
		border-radius: var(--radius-md);
		overflow: hidden;
		background: var(--bg-surface);
		box-shadow: 0 0 0 1px var(--border-subtle);
		transition:
			transform var(--dur-med) var(--ease-out),
			box-shadow var(--dur-med) var(--ease-out);
	}

	.cover-card:focus-visible {
		outline: none;
	}

	.cover-card:hover .cover-frame,
	.cover-card:focus-visible .cover-frame {
		transform: translateY(-4px);
		box-shadow:
			0 0 0 1px var(--border-hover),
			var(--shadow-cover);
	}

	.cover-card:focus-visible:not(.is-selected) .cover-frame {
		box-shadow:
			0 0 0 2px var(--accent-border),
			var(--shadow-cover);
	}

	.cover-card.is-selected .cover-frame {
		box-shadow:
			0 0 0 2px var(--accent),
			var(--shadow-cover);
	}

	.cover-card.is-selected.is-completed .cover-frame {
		box-shadow:
			0 0 0 2px var(--gold),
			var(--shadow-cover);
	}

	.cover-frame img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
		transition: transform var(--dur-slow) var(--ease-out);
	}

	.cover-card:hover .cover-frame img {
		transform: scale(1.035);
	}

	.cover-fallback {
		width: 100%;
		height: 100%;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		padding: 14px;
		background: linear-gradient(160deg, #2a2a2a 0%, #171717 100%);
		text-align: center;
	}

	.cover-monogram {
		font-size: 28px;
		font-weight: 800;
		letter-spacing: -0.04em;
		color: rgba(255, 255, 255, 0.24);
	}

	.cover-fallback-name {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-secondary);
		display: -webkit-box;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		-webkit-box-orient: vertical;
		overflow: hidden;
		line-height: 1.3;
	}

	.cover-progress-track {
		position: absolute;
		left: 0;
		right: 0;
		bottom: 0;
		height: 2px;
		background: rgba(0, 0, 0, 0.45);
	}

	.cover-progress-fill {
		height: 100%;
		background: var(--accent);
		transition: width var(--dur-med) var(--ease-out);
	}

	.cover-progress-fill.is-gold {
		background: var(--gold);
	}

	.cover-meta {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		padding: 0 2px;
	}

	.cover-title {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		line-height: 1.3;
	}

	.cover-sub {
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-muted);
		line-height: 1.3;
	}

	.cover-sub.is-gold {
		color: var(--gold-bright);
	}

	@media (prefers-reduced-motion: reduce) {
		.cover-card,
		.cover-frame,
		.cover-frame img,
		.cover-progress-fill {
			transition: none;
		}

		.cover-card:hover .cover-frame,
		.cover-card:focus-visible .cover-frame,
		.cover-card:hover .cover-frame img {
			transform: none;
		}
	}
</style>
