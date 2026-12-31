<script lang="ts">
	// src/lib/game/GameProgressMap.svelte
	import { SvelteSet } from 'svelte/reactivity';
	import {
		getRarityCssVar,
		getRarityTier7,
		getRarityTierIndex,
		type Achievement
	} from '$lib/stores/Games.js';
	import { i18n, rarityLabelByIndex } from '$lib/stores/i18n.js';

	interface Props {
		mapAchievements: Achievement[];
		unlockedCount: number;
		totalCount: number;
		revealed: boolean;
		onSelectAchievement: (key: string) => void;
	}

	let { mapAchievements, unlockedCount, totalCount, revealed, onSelectAchievement }: Props =
		$props();

	let failedIcons = new SvelteSet<string>();

	let isCompleted = $derived(totalCount > 0 && unlockedCount >= totalCount);
	let overallPct = $derived(
		totalCount <= 0
			? 0
			: unlockedCount >= totalCount
				? 100
				: Math.min(99, Math.max(0, Math.round((unlockedCount / totalCount) * 100)))
	);

	function handleIconError(token: string) {
		failedIcons.add(token);
	}
</script>

<div class="progress-map">
	<header class="map-intro">
		<div class="map-intro-top">
			<div class="map-intro-copy">
				<h2>{$i18n.t('game.shareCard')}</h2>
				<p>{$i18n.t('game.timelineStepHint')}</p>
			</div>
			<div class="map-overall-progress tabular-nums" class:is-completed={isCompleted}>
				<span>{unlockedCount} / {totalCount}</span>
				<span class="map-overall-sep">•</span>
				<span>{overallPct}%</span>
			</div>
		</div>
		<div class="map-overall-track" aria-hidden="true">
			<div
				class="map-overall-fill"
				class:is-completed={isCompleted}
				style:width="{totalCount > 0 ? Math.min(100, (unlockedCount / totalCount) * 100) : 0}%"
			></div>
		</div>
	</header>

	<div class="map-track">
		{#each mapAchievements as ach, index (ach.key)}
			{@const isUnlocked = ach.unlocked || Boolean(ach.unlocked_time)}
			{@const isMasked = !revealed && Boolean(ach.hidden) && !isUnlocked}
			{@const displayName = isMasked ? $i18n.t('game.secretAchievement') : ach.name || ach.key}
			{@const displayDesc = isMasked
				? $i18n.t('game.descHidden')
				: ach.desc || $i18n.t('game.achievementToUnlock')}
			{@const tier = getRarityTier7(ach.completionpercentage)}
			{@const rarityColor = getRarityCssVar(tier)}
			{@const pctNum = parseFloat((ach.completionpercentage || '').replace(',', '.'))}
			{@const hasPct = Number.isFinite(pctNum)}
			{@const tierLabel = hasPct
				? rarityLabelByIndex($i18n.language, getRarityTierIndex(tier))
				: $i18n.t('game.unknown')}
			{@const pctBar = hasPct ? Math.min(Math.max(pctNum, 0), 100) : 0}
			{@const iconSrc = isUnlocked ? ach.icon || ach.icon_gray : ach.icon_gray || ach.icon}
			{@const iconToken = `${ach.key}:${iconSrc || ''}`}

			<button
				type="button"
				class="map-card"
				class:unlocked={isUnlocked}
				class:is-game-completed={isCompleted && isUnlocked}
				onclick={() => onSelectAchievement(ach.key)}
				aria-label={$i18n.t('game.viewDescriptionAria', { name: displayName })}
			>
				<div
					class="map-index tabular-nums"
					class:unlocked={isUnlocked}
					class:is-completed={isCompleted && isUnlocked}
					aria-label={$i18n.t('game.stepIndexAria', {
						index: index + 1,
						total: mapAchievements.length
					})}
				>
					<span>{index + 1}</span>
					<small>/{mapAchievements.length}</small>
				</div>

				<div
					class="map-icon"
					class:has-rarity-glow={isUnlocked && hasPct}
					data-rarity={isUnlocked && hasPct ? tier : undefined}
					style:--rarity-color={isUnlocked && hasPct ? rarityColor : undefined}
				>
					{#if isMasked}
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
							<rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
							<path d="M7 11V7a5 5 0 0 1 10 0v4" />
						</svg>
					{:else if iconSrc && !failedIcons.has(iconToken)}
						<img
							src={iconSrc}
							alt=""
							class:muted={!isUnlocked}
							loading="lazy"
							decoding="async"
							onerror={() => handleIconError(iconToken)}
						/>
					{:else}
						<svg
							width="18"
							height="18"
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
							<path d="M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22" />
							<path d="M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22" />
							<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
						</svg>
					{/if}
				</div>

				<div class="map-content">
					<div class="map-title" class:is-masked={isMasked} class:is-locked={!isUnlocked}>
						{displayName}
					</div>
					<div class="map-desc" class:is-masked={isMasked}>{displayDesc}</div>
					<div class="map-meta">
						<span class="map-rarity tabular-nums" title={tierLabel}>
							<span class="map-rarity-dot" style:background={rarityColor} aria-hidden="true"></span>
							<span>{hasPct ? `${pctNum.toFixed(1)}%` : '—'}</span>
						</span>
						<div class="map-rarity-track" aria-hidden="true">
							<div
								class="map-rarity-fill"
								class:unlocked={isUnlocked}
								class:is-completed={isCompleted && isUnlocked}
								style:width="{pctBar}%"
							></div>
						</div>
					</div>
				</div>

				<div
					class="map-status"
					class:unlocked={isUnlocked}
					class:is-completed={isCompleted && isUnlocked}
					aria-hidden="true"
				>
					{#if isUnlocked}
						<svg
							width="12"
							height="12"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.8"
							stroke-linecap="round"
							stroke-linejoin="round"
						>
							<polyline points="20 6 9 17 4 12" />
						</svg>
					{:else}
						<svg width="6" height="6" viewBox="0 0 8 8" fill="currentColor">
							<circle cx="4" cy="4" r="3" />
						</svg>
					{/if}
				</div>
			</button>
		{/each}
	</div>
</div>

<style>
	.progress-map {
		display: flex;
		flex-direction: column;
		gap: 20px;
	}

	.map-intro {
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 18px 20px;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
	}

	.map-intro-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
	}

	.map-intro-copy {
		min-width: 0;
	}

	.map-intro h2 {
		margin: 0 0 3px;
		font-size: 15px;
		font-weight: 700;
		letter-spacing: -0.01em;
		color: var(--text-primary);
	}

	.map-intro p {
		margin: 0;
		font-size: 12.5px;
		color: var(--text-muted);
	}

	.map-overall-progress {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		color: var(--text-primary);
		font-size: 15px;
		font-weight: 700;
		white-space: nowrap;
	}

	.map-overall-progress.is-completed {
		color: var(--gold);
	}

	.map-overall-sep {
		color: var(--text-muted);
		font-weight: 500;
	}

	.map-overall-track {
		width: 100%;
		height: 5px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.map-overall-fill {
		height: 100%;
		border-radius: inherit;
		background: var(--accent);
		transition: width var(--dur-slow, 350ms) var(--ease-out);
	}

	.map-overall-fill.is-completed {
		background: var(--gold);
	}

	.map-track {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 12px;
	}

	@media (max-width: 900px) {
		.map-track {
			grid-template-columns: 1fr;
		}
	}

	.map-card {
		width: 100%;
		min-width: 0;
		min-height: 78px;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 12px 14px;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: 14px;
		color: inherit;
		font-family: inherit;
		text-align: left;
		cursor: pointer;
		transition:
			border-color var(--dur-fast, 160ms) var(--ease-out),
			background var(--dur-fast, 160ms) var(--ease-out),
			transform var(--dur-fast, 160ms) var(--ease-out),
			box-shadow var(--dur-med, 220ms) var(--ease-out);
	}

	.map-card:hover {
		transform: translateY(-1px);
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	.map-card.unlocked {
		border-color: var(--border-hover);
	}

	.map-card.unlocked:hover {
		border-color: var(--accent-border, var(--border-hover));
	}

	.map-card.is-game-completed:hover {
		border-color: color-mix(in srgb, var(--gold) 55%, transparent);
	}

	.map-index {
		min-width: 38px;
		height: 38px;
		padding: 0 8px;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-pill);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 1px;
		color: var(--text-muted);
		background: var(--bg-base);
		font-size: 12px;
		font-weight: 700;
		white-space: nowrap;
		transition:
			border-color var(--dur-fast, 160ms) var(--ease-out),
			color var(--dur-fast, 160ms) var(--ease-out),
			transform var(--dur-fast, 160ms) var(--ease-out);
	}

	.map-index small {
		font-size: 9px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.map-index.unlocked {
		border-color: var(--accent-border, color-mix(in srgb, var(--accent) 45%, transparent));
		color: var(--accent);
	}

	.map-index.is-completed {
		border-color: color-mix(in srgb, var(--gold) 55%, transparent);
		color: var(--gold);
	}

	.map-icon {
		width: 42px;
		height: 42px;
		border-radius: 10px;
		overflow: hidden;
		flex-shrink: 0;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		transition:
			transform var(--dur-fast, 160ms) var(--ease-out),
			box-shadow var(--dur-med, 220ms) var(--ease-out),
			border-color var(--dur-med, 220ms) var(--ease-out);
	}

	.map-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 42%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 28%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 18%, transparent);
	}

	.map-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 22%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 13%, transparent);
	}

	.map-icon.has-rarity-glow[data-rarity='epic'],
	.map-icon.has-rarity-glow[data-rarity='legendary'],
	.map-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 54%, transparent);
		box-shadow:
			0 0 13px color-mix(in srgb, var(--rarity-color) 36%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.map-card:hover .map-icon {
		transform: scale(1.04);
	}

	.map-card:hover .map-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 58%, transparent);
		box-shadow:
			0 0 14px color-mix(in srgb, var(--rarity-color) 38%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 26%, transparent);
	}

	.map-card:hover .map-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 32%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 20%, transparent);
	}

	.map-card:hover .map-icon.has-rarity-glow[data-rarity='epic'],
	.map-card:hover .map-icon.has-rarity-glow[data-rarity='legendary'],
	.map-card:hover .map-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 70%, transparent);
		box-shadow:
			0 0 17px color-mix(in srgb, var(--rarity-color) 46%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 32%, transparent);
	}

	.map-icon img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.map-icon img.muted {
		opacity: 0.55;
		filter: grayscale(0.65);
	}

	:global([data-theme='light']) .map-icon img.muted {
		opacity: 0.65;
		filter: grayscale(0.6);
	}

	.map-content {
		flex: 1;
		min-width: 0;
	}

	.map-title {
		color: var(--text-primary);
		font-size: 13.5px;
		font-weight: 600;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.map-title.is-locked {
		color: var(--text-secondary);
	}

	.map-title.is-masked {
		color: var(--text-muted);
	}

	.map-desc {
		color: var(--text-secondary);
		font-size: 12px;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		margin-top: 2px;
	}

	.map-desc.is-masked {
		color: var(--text-muted);
		font-style: italic;
	}

	.map-meta {
		display: flex;
		align-items: center;
		gap: 10px;
		margin-top: 7px;
	}

	.map-rarity {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 11.5px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.map-rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.map-rarity-track {
		height: 4px;
		flex: 1;
		min-width: 28px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.map-rarity-fill {
		height: 100%;
		border-radius: inherit;
		background: var(--text-muted);
		transition: width var(--dur-slow, 350ms) var(--ease-out);
	}

	.map-rarity-fill.unlocked {
		background: var(--accent);
	}

	.map-rarity-fill.is-completed {
		background: var(--gold);
	}

	.map-status {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		transition:
			transform var(--dur-fast, 160ms) var(--ease-out),
			background var(--dur-fast, 160ms) var(--ease-out),
			border-color var(--dur-fast, 160ms) var(--ease-out);
	}

	.map-card:hover .map-status {
		transform: scale(1.06);
	}

	.map-status.unlocked {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
	}

	.map-status.is-completed {
		background: var(--gold);
		color: var(--completed-text);
		border-color: transparent;
	}

	@media (max-width: 520px) {
		.map-card {
			padding: 10px 12px;
			gap: 10px;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.map-overall-fill,
		.map-card,
		.map-index,
		.map-icon,
		.map-rarity-fill,
		.map-status {
			transition: none;
		}

		.map-card:hover,
		.map-card:hover .map-icon,
		.map-card:hover .map-status {
			transform: none;
		}
	}
</style>
