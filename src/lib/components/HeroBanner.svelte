<script lang="ts">
	// src/lib/components/HeroBanner.svelte
	import type { Snippet } from 'svelte';
	import type { Game } from '$lib/stores/Games.js';
	import {
		customArtwork,
		filterAvailableUrls,
		getGameHeroCandidates,
		getGameLogoCandidates,
		isArtworkUrlFailed,
		markArtworkUrlFailed
	} from '$lib/stores/customArtwork.js';
	import { i18n } from '$lib/stores/i18n.js';

	interface Props {
		game: Game | null;
		metaParts?: string[];
		tags?: string[];
		isRunning?: boolean;
		compact?: boolean;
		actions?: Snippet;
		topRight?: Snippet;
		bottomExtra?: Snippet;
		empty?: Snippet;
	}

	let {
		game,
		metaParts = [],
		tags = [],
		isRunning = false,
		compact = false,
		actions,
		topRight,
		bottomExtra,
		empty
	}: Props = $props();

	let heroIndex = $state(0);
	let logoIndex = $state(0);
	let heroLoaded = $state(false);
	let logoLoaded = $state(false);
	let heroInstant = $state(false);
	let logoInstant = $state(false);

	let heroCandidates = $derived(
		game ? filterAvailableUrls(getGameHeroCandidates(game, $customArtwork[game.id])) : []
	);
	let logoCandidates = $derived(
		game ? filterAvailableUrls(getGameLogoCandidates(game, $customArtwork[game.id])) : []
	);
	let heroSrc = $derived(heroCandidates[heroIndex] ?? '');
	let logoSrc = $derived(logoCandidates[logoIndex] ?? '');

	$effect(() => {
		void heroCandidates;
		heroIndex = 0;
		heroLoaded = false;
		heroInstant = false;
	});

	$effect(() => {
		void logoCandidates;
		logoIndex = 0;
		logoLoaded = false;
		logoInstant = false;
	});

	function markIfCached(node: HTMLImageElement, onReady: () => void) {
		if (node.complete && node.naturalWidth > 0) {
			onReady();
		}
		return {
			update(nextOnReady: () => void) {
				onReady = nextOnReady;
				if (node.complete && node.naturalWidth > 0) {
					onReady();
				}
			}
		};
	}

	function handleHeroError() {
		const failed = heroCandidates[heroIndex];
		if (failed) markArtworkUrlFailed(failed);
		heroLoaded = false;
		heroInstant = false;
		let next = heroIndex + 1;
		while (next < heroCandidates.length && isArtworkUrlFailed(heroCandidates[next])) {
			next += 1;
		}
		heroIndex = next;
	}

	function handleLogoError() {
		const failed = logoCandidates[logoIndex];
		if (failed) markArtworkUrlFailed(failed);
		logoLoaded = false;
		logoInstant = false;
		let next = logoIndex + 1;
		while (next < logoCandidates.length && isArtworkUrlFailed(logoCandidates[next])) {
			next += 1;
		}
		logoIndex = next;
	}
</script>

<section class="hero-banner" class:is-compact={compact}>
	{#if game && heroSrc}
		{#key heroSrc}
			<img
				src={heroSrc}
				alt=""
				class="hero-bg"
				class:is-loaded={heroLoaded}
				class:is-instant={heroInstant}
				fetchpriority="high"
				decoding="async"
				use:markIfCached={() => {
					heroLoaded = true;
					heroInstant = true;
				}}
				onload={() => (heroLoaded = true)}
				onerror={handleHeroError}
			/>
		{/key}
	{/if}

	<div class="hero-fade-left" aria-hidden="true"></div>
	<div class="hero-fade-bottom" aria-hidden="true"></div>

	<div class="hero-inner">
		{#if topRight}
			<div class="hero-top-right">
				{@render topRight()}
			</div>
		{/if}

		{#if game}
			<div class="hero-content">
				<div class="hero-identity">
					{#if logoSrc}
						{#key logoSrc}
							<img
								src={logoSrc}
								alt={game.name || game.id}
								class="hero-logo"
								class:is-loaded={logoLoaded}
								class:is-instant={logoInstant}
								use:markIfCached={() => {
									logoLoaded = true;
									logoInstant = true;
								}}
								onload={() => (logoLoaded = true)}
								onerror={handleLogoError}
							/>
						{/key}
					{/if}
					{#if !logoSrc || !logoLoaded}
						<h1 class="hero-title">{game.name || game.id}</h1>
					{/if}
				</div>

				{#if metaParts.length > 0 || isRunning}
					<p class="hero-meta tabular-nums">
						{#if isRunning}
							<span class="running-indicator">
								<span class="running-dot" aria-hidden="true"></span>
								<span>{$i18n.t('topbar.playing')}</span>
							</span>
							{#if metaParts.length > 0}<span class="meta-sep">•</span>{/if}
						{/if}
						{#each metaParts as part, idx (idx)}
							{#if idx > 0}<span class="meta-sep">•</span>{/if}
							<span>{part}</span>
						{/each}
					</p>
				{/if}

				{#if tags.length > 0}
					<div class="hero-tags">
						{#each tags as tag (tag)}
							<span class="hero-tag">{tag}</span>
						{/each}
					</div>
				{/if}

				{#if actions}
					<div class="hero-actions">
						{@render actions()}
					</div>
				{/if}
			</div>
		{:else if empty}
			<div class="hero-empty">
				{@render empty()}
			</div>
		{/if}

		{#if bottomExtra}
			<div class="hero-bottom-extra">
				{@render bottomExtra()}
			</div>
		{/if}
	</div>
</section>

<style>
	.hero-banner {
		position: relative;
		width: 100%;
		min-height: 410px;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		overflow: hidden;
		background: var(--bg-base);
	}

	.hero-banner.is-compact {
		min-height: 320px;
	}

	.hero-bg {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		object-fit: cover;
		object-position: center 22%;
		opacity: 0;
		transition: opacity 120ms var(--ease-out);
		pointer-events: none;
		user-select: none;
	}

	.hero-bg.is-loaded {
		opacity: 0.72;
	}

	:global([data-theme='light']) .hero-bg.is-loaded {
		opacity: 0.68;
	}

	.hero-bg.is-instant {
		transition: none;
	}

	.hero-fade-left {
		position: absolute;
		inset: 0;
		background: linear-gradient(
			90deg,
			color-mix(in srgb, var(--bg-base) 92%, transparent) 0%,
			color-mix(in srgb, var(--bg-base) 65%, transparent) 38%,
			color-mix(in srgb, var(--bg-base) 14%, transparent) 75%,
			transparent 100%
		);
		pointer-events: none;
	}

	.hero-fade-bottom {
		position: absolute;
		inset: 0;
		background: linear-gradient(
			180deg,
			color-mix(in srgb, var(--bg-base) 38%, transparent) 0%,
			color-mix(in srgb, var(--bg-base) 8%, transparent) 32%,
			color-mix(in srgb, var(--bg-base) 72%, transparent) 76%,
			var(--bg-base) 100%
		);
		pointer-events: none;
	}

	:global([data-theme='light']) .hero-fade-left {
		background: linear-gradient(
			90deg,
			color-mix(in srgb, var(--bg-base) 94%, transparent) 0%,
			color-mix(in srgb, var(--bg-base) 74%, transparent) 42%,
			color-mix(in srgb, var(--bg-base) 16%, transparent) 78%,
			transparent 100%
		);
	}

	:global([data-theme='light']) .hero-fade-bottom {
		background: linear-gradient(
			180deg,
			color-mix(in srgb, var(--bg-base) 34%, transparent) 0%,
			color-mix(in srgb, var(--bg-base) 12%, transparent) 35%,
			color-mix(in srgb, var(--bg-base) 78%, transparent) 76%,
			var(--bg-base) 100%
		);
	}

	.hero-inner {
		position: relative;
		z-index: 2;
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: var(--topbar-clearance) var(--page-gutter) 28px;
		display: flex;
		flex-direction: column;
		justify-content: flex-end;
		flex: 1;
		gap: 20px;
		min-width: 0;
	}

	.hero-top-right {
		align-self: flex-end;
		max-width: 100%;
		display: flex;
		align-items: center;
		gap: 8px;
		flex-wrap: wrap;
		justify-content: flex-end;
		z-index: 4;
	}

	@keyframes heroContentIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	.hero-content {
		display: flex;
		flex-direction: column;
		gap: 14px;
		max-width: min(680px, 100%);
		min-width: 0;
		margin-top: auto;
		animation: heroContentIn 75ms var(--ease-out) both;
	}

	@media (max-width: 640px) {
		.hero-top-right {
			align-self: flex-start;
			justify-content: flex-start;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.hero-content {
			animation: none;
		}

		.hero-bg,
		.hero-logo {
			transition: none;
		}
	}

	.hero-identity {
		position: relative;
		min-height: 52px;
		max-width: 100%;
		display: flex;
		align-items: flex-end;
	}

	.hero-logo {
		max-height: 92px;
		max-width: min(440px, 100%);
		width: auto;
		height: auto;
		object-fit: contain;
		object-position: left bottom;
		opacity: 0;
		transition: opacity 120ms var(--ease-out);
		filter: drop-shadow(0 8px 24px rgba(0, 0, 0, 0.5));
	}

	.hero-logo:not(.is-loaded) {
		position: absolute;
		left: 0;
		bottom: 0;
		pointer-events: none;
	}

	:global([data-theme='light']) .hero-logo {
		filter: drop-shadow(0 2px 10px rgba(0, 0, 0, 0.45)) drop-shadow(0 0 1px rgba(0, 0, 0, 0.35));
	}

	.hero-logo.is-loaded {
		opacity: 1;
	}

	.hero-logo.is-instant {
		transition: none;
	}

	.hero-title {
		font-size: clamp(28px, 3.8vw, 46px);
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.08;
		color: var(--text-primary);
		margin: 0;
		overflow-wrap: anywhere;
		text-shadow: 0 2px 20px rgba(0, 0, 0, 0.45);
	}

	:global([data-theme='light']) .hero-title {
		text-shadow: none;
	}

	.hero-meta {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px;
		font-size: 13.5px;
		font-weight: 500;
		color: var(--text-secondary);
		margin: 0;
	}

	.meta-sep {
		color: var(--text-muted);
	}

	.running-indicator {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		color: var(--status-ok);
		font-weight: 600;
	}

	.running-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--status-ok);
		flex-shrink: 0;
	}

	.hero-tags {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	.hero-tag {
		display: inline-flex;
		align-items: center;
		height: 24px;
		padding: 0 10px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		backdrop-filter: blur(10px);
		-webkit-backdrop-filter: blur(10px);
	}

	.hero-actions {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 10px;
		margin-top: 4px;
	}

	.hero-bottom-extra {
		width: 100%;
		min-width: 0;
	}

	.hero-empty {
		margin-top: auto;
		padding: 20px 0;
	}
</style>
