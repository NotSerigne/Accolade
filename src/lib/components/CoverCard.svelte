<script lang="ts">
	// src/lib/components/CoverCard.svelte
	import type { Game } from '$lib/stores/Games.js';
	import {
		customArtwork,
		getGameCoverCandidates,
		isArtworkUrlFailed,
		markArtworkUrlFailed
	} from '$lib/stores/customArtwork.js';
	import { settings } from '$lib/stores/settings.js';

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
	let displayPct = $derived(Math.round(completed ? 100 : safePct));
	let hasCustomAccent = $derived.by(() => {
		const normalized = ($settings.accentColor || '').trim().toLowerCase();
		return normalized !== '' && normalized !== '#ffffff' && normalized !== '#18181b';
	});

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
	<div class="cover-frame" class:is-custom-accent={hasCustomAccent}>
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
			<span class="cover-pct-badge tabular-nums" class:is-completed={completed}>
				<span class="cover-pct-dot" aria-hidden="true"></span>
				<span>{displayPct}%</span>
			</span>
			<div class="cover-bottom-scrim" aria-hidden="true"></div>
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
					{unlockedCount}/{totalCount}
				{:else}
					{displayPct}%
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
			transform 220ms var(--ease-spring),
			box-shadow 200ms var(--ease-out);
	}

	.cover-frame::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: inherit;
		pointer-events: none;
		z-index: 3;
		box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
		opacity: 0;
		transition: opacity var(--dur-med) var(--ease-out);
	}

	:global([data-theme='light']) .cover-frame::after {
		box-shadow: inset 0 0 0 1px rgba(24, 24, 27, 0.12);
	}

	.cover-card:focus-visible {
		outline: none;
	}

	.cover-card:hover .cover-frame::after,
	.cover-card:focus-visible .cover-frame::after,
	.cover-card.is-selected .cover-frame::after {
		opacity: 1;
	}

	.cover-card:hover .cover-frame,
	.cover-card:focus-visible .cover-frame {
		transform: translateY(-4px);
		box-shadow:
			0 0 0 1.5px var(--accent-border),
			0 0 0 4px var(--accent-soft),
			var(--shadow-cover);
	}

	.cover-card.is-selected .cover-frame {
		box-shadow:
			0 0 0 2px var(--accent),
			0 0 0 5px var(--accent-soft),
			var(--shadow-cover);
	}

	.cover-card.is-selected.is-completed .cover-frame {
		box-shadow:
			0 0 0 2px var(--gold),
			0 0 0 5px color-mix(in srgb, var(--gold) 22%, transparent),
			var(--shadow-cover);
	}

	.cover-frame img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center;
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

	:global([data-theme='light']) .cover-fallback {
		background: linear-gradient(160deg, var(--bg-surface-elevated) 0%, #dcdce0 100%);
	}

	.cover-monogram {
		font-size: 28px;
		font-weight: 800;
		letter-spacing: -0.04em;
		color: rgba(255, 255, 255, 0.24);
	}

	:global([data-theme='light']) .cover-monogram {
		color: rgba(24, 24, 27, 0.22);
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

	.cover-pct-badge {
		position: absolute;
		top: 8px;
		right: 8px;
		z-index: 2;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		height: 20px;
		padding: 0 7px;
		border-radius: var(--radius-pill);
		background: rgba(14, 14, 16, 0.78);
		backdrop-filter: blur(10px);
		-webkit-backdrop-filter: blur(10px);
		border: 1px solid rgba(255, 255, 255, 0.14);
		font-size: 10.5px;
		font-weight: 700;
		line-height: 1;
		color: #ffffff;
		pointer-events: none;
	}

	.cover-pct-badge.is-completed {
		border-color: rgba(250, 204, 21, 0.45);
		color: #fde047;
	}

	.cover-pct-dot {
		width: 5px;
		height: 5px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
	}

	.cover-pct-badge.is-completed .cover-pct-dot {
		background: var(--gold-bright);
	}

	.cover-bottom-scrim {
		position: absolute;
		inset: auto 0 0 0;
		height: 34px;
		background: linear-gradient(180deg, transparent 0%, rgba(0, 0, 0, 0.62) 100%);
		pointer-events: none;
		z-index: 1;
	}

	.cover-progress-track {
		position: absolute;
		left: 10px;
		right: 10px;
		bottom: 10px;
		height: 5px;
		z-index: 2;
		border-radius: var(--radius-pill);
		background: rgba(255, 255, 255, 0.24);
		box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
		overflow: hidden;
		pointer-events: none;
	}

	.cover-progress-fill {
		height: 100%;
		min-width: 5px;
		border-radius: var(--radius-pill);
		background: var(--accent);
		box-shadow: 0 0 8px var(--accent-glow);
		transition: width var(--dur-med) var(--ease-out);
	}

	.cover-progress-fill.is-gold {
		background: var(--gold-bright);
		box-shadow: 0 0 8px rgba(250, 204, 21, 0.4);
	}

	/* Keep always-dark cover overlays legible in light mode */
	:global([data-theme='light']) .cover-frame:not(.is-custom-accent) .cover-pct-dot {
		background: #ffffff;
	}

	:global([data-theme='light'])
		.cover-frame:not(.is-custom-accent)
		.cover-progress-fill:not(.is-gold) {
		background: #ffffff;
		box-shadow: 0 0 8px rgba(255, 255, 255, 0.35);
	}

	:global([data-theme='light']) .cover-frame.is-custom-accent .cover-pct-dot,
	:global([data-theme='light']) .cover-frame.is-custom-accent .cover-progress-fill:not(.is-gold) {
		background: color-mix(in srgb, var(--accent) 72%, #ffffff 28%);
	}

	:global([data-theme='light']) .cover-pct-badge.is-completed .cover-pct-dot,
	:global([data-theme='light']) .cover-progress-fill.is-gold {
		background: #facc15;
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

	:global([data-theme='light']) .cover-sub.is-gold {
		color: var(--gold);
	}

	@media (prefers-reduced-transparency: reduce) {
		.cover-pct-badge {
			background: rgba(14, 14, 16, 0.94);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.cover-card,
		.cover-frame,
		.cover-frame::after,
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
