<script lang="ts">
	// src/lib/AchievementNotif.svelte
	import { getRarityCssVar, getRarityTier7 } from '$lib/stores/Games.js';
	import { i18n } from '$lib/stores/i18n.js';
	import type { NotifAchievement, NotifStyle } from '$lib/stores/settings.js';

	type Position =
		| 'top-left'
		| 'top-center'
		| 'top-right'
		| 'bottom-left'
		| 'bottom-center'
		| 'bottom-right';

	interface Props {
		achievement: NotifAchievement | null;
		visible: boolean;
		position?: Position;
		notifStyle?: NotifStyle;
		preview?: boolean;
	}

	let {
		achievement,
		visible,
		position = 'top-right',
		notifStyle = 'accolade',
		preview = false
	}: Props = $props();

	const RING_SIZE = 46;
	const RING_CENTER = RING_SIZE / 2;
	const RING_RADIUS = 20.5;
	const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;
	const PLATINUM_COLOR = 'var(--gold, #eab308)';

	const isProgress = $derived(Boolean(achievement?.is_progress));
	const isPlatinum = $derived(Boolean(achievement?.is_platinum));
	const progressCurrent = $derived(achievement?.progress_current ?? 0);
	const progressMax = $derived(achievement?.progress_max ?? 0);

	const milestonePct = $derived(
		achievement?.progress_milestone ??
			(progressMax > 0 ? Math.min(100, Math.round((progressCurrent / progressMax) * 100)) : 0)
	);

	const barPct = $derived(
		progressMax > 0
			? Math.max(0, Math.min(100, (progressCurrent / progressMax) * 100))
			: Math.max(0, Math.min(100, milestonePct))
	);

	const rarityTier = $derived(getRarityTier7(achievement?.completionpercentage));
	const rarityColor = $derived(isPlatinum ? PLATINUM_COLOR : getRarityCssVar(rarityTier));

	const ringDash = $derived(
		achievement?.unlocked != null && achievement?.total
			? Math.max(0, Math.min(1, achievement.unlocked / achievement.total)) * RING_CIRCUMFERENCE
			: 0
	);

	const fractionText = $derived(
		achievement?.unlocked != null && achievement?.total != null
			? `${achievement.unlocked}/${achievement.total}`
			: ''
	);

	function fmtProg(n: number | undefined): string {
		if (n == null) return '0';
		return Number.isInteger(n) ? String(n) : n.toFixed(1);
	}

	const headerLabel = $derived(
		isPlatinum
			? $i18n.t('notif.platinum')
			: isProgress
				? $i18n.t('notif.progress')
				: $i18n.t('notif.unlocked')
	);

	const formattedDate = $derived.by(() => {
		if (!achievement?.unlocked_time) return null;
		const d = new Date(achievement.unlocked_time * 1000);
		return (
			d.toLocaleDateString($i18n.locale, { day: '2-digit', month: '2-digit', year: 'numeric' }) +
			' · ' +
			d.toLocaleTimeString($i18n.locale, { hour: '2-digit', minute: '2-digit' })
		);
	});

	const hasMeta = $derived(
		Boolean(
			achievement?.rarity ||
			achievement?.completionpercentage != null ||
			(formattedDate && notifStyle === 'accolade')
		)
	);

	const animationClass = $derived.by(() => {
		if (preview) return '';
		switch (position) {
			case 'top-left':
			case 'bottom-left':
				return 'slide-right';
			case 'top-right':
			case 'bottom-right':
				return 'slide-left';
			case 'top-center':
				return 'slide-down';
			case 'bottom-center':
				return 'slide-up';
			default:
				return 'slide-left';
		}
	});
</script>

{#if achievement}
	<div
		class="notif-wrapper"
		class:visible
		class:is-progress={isProgress}
		class:is-platinum={isPlatinum}
		class:is-preview={preview}
		data-skin={notifStyle}
		style:--notif-rarity={rarityColor}
	>
		{#if isProgress}
			{#key achievement}
				<div class="card progress-card {animationClass}">
					<div class="progress-head">
						<div class="progress-icon-wrap">
							{#if notifStyle === 'xbox360'}
								<div class="xbox-orb xbox-orb-sm" aria-hidden="true">
									<svg width="16" height="16" viewBox="0 0 24 24" fill="none">
										<path
											d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6m12 5h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22m7-7.34V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
										/>
									</svg>
								</div>
							{:else if achievement.icon}
								<img
									src={achievement.icon}
									alt={$i18n.t('screenshots.achievementIconAlt')}
									class="progress-icon"
								/>
							{:else}
								<div class="progress-icon-fallback" aria-hidden="true">
									<svg width="16" height="16" viewBox="0 0 24 24" fill="none">
										<path
											d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6m12 5h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22m7-7.34V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z"
											stroke="currentColor"
											stroke-width="1.8"
											stroke-linecap="round"
											stroke-linejoin="round"
										/>
									</svg>
								</div>
							{/if}
						</div>

						<div class="progress-title-col">
							<div class="progress-kicker">{$i18n.t('notif.progress')}</div>
							<div class="progress-title">{achievement.name}</div>
						</div>

						<div class="progress-metrics">
							<span class="progress-counter">
								{fmtProg(progressCurrent)}/{fmtProg(progressMax)}
							</span>
							<span class="milestone-badge">{milestonePct}%</span>
						</div>
					</div>

					<div
						class="progress-track"
						role="progressbar"
						aria-valuenow={milestonePct}
						aria-valuemin={0}
						aria-valuemax={100}
					>
						<div class="progress-bar" style="--bar-width: {barPct}%;"></div>
					</div>
				</div>
			{/key}
		{:else}
			{#key achievement}
				<div class="card {animationClass}" class:card-platinum={isPlatinum}>
					<div class="body">
						<div class="icon-wrap">
							{#if notifStyle === 'xbox360'}
								<div class="xbox-orb" class:xbox-orb-platinum={isPlatinum} aria-hidden="true">
									<svg width="20" height="20" viewBox="0 0 24 24" fill="none">
										<path
											d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6m12 5h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22m7-7.34V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
										/>
									</svg>
								</div>
							{:else if achievement.icon}
								<img
									src={achievement.icon}
									alt={$i18n.t('screenshots.achievementIconAlt')}
									class="icon"
								/>
							{:else}
								<div class="icon-placeholder" aria-hidden="true">
									<svg width="22" height="22" viewBox="0 0 24 24" fill="none">
										<path
											d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6m12 5h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22m7-7.34V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22M18 2H6v7a6 6 0 0 0 12 0V2Z"
											stroke="currentColor"
											stroke-width="1.6"
											stroke-linecap="round"
											stroke-linejoin="round"
										/>
									</svg>
								</div>
							{/if}
						</div>

						<div class="info">
							<div class="skin-kicker" class:skin-kicker-platinum={isPlatinum}>
								{#if notifStyle === 'accolade'}
									<span class="kicker-dot" class:kicker-dot-platinum={isPlatinum} aria-hidden="true"
									></span>
								{/if}
								<span class="kicker-text">{headerLabel}</span>
							</div>
							<div class="name">{achievement.name}</div>
							{#if achievement.desc}
								<div class="desc">{achievement.desc}</div>
							{/if}
							{#if hasMeta}
								<div class="meta">
									{#if achievement.rarity}
										<span class="rarity">{achievement.rarity}</span>
									{/if}
									{#if achievement.completionpercentage != null}
										{#if achievement.rarity}
											<span class="meta-sep" aria-hidden="true">·</span>
										{/if}
										<span class="pct">{achievement.completionpercentage}%</span>
									{/if}
									{#if formattedDate && notifStyle === 'accolade'}
										{#if achievement.rarity || achievement.completionpercentage != null}
											<span class="meta-sep" aria-hidden="true">·</span>
										{/if}
										<span class="date">{formattedDate}</span>
									{/if}
								</div>
							{/if}
						</div>

						{#if notifStyle === 'ps5'}
							<div class="ps5-trophy" class:ps5-trophy-platinum={isPlatinum} aria-hidden="true">
								<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor">
									<path
										d="M19 4h-2V3a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v1H5a1 1 0 0 0-1 1v2a4 4 0 0 0 3.23 3.93A5.02 5.02 0 0 0 11 13.9V17H8a1 1 0 0 0-1 1v2H6a1 1 0 0 0 0 2h12a1 1 0 0 0 0-2h-1v-2a1 1 0 0 0-1-1h-3v-3.1a5.02 5.02 0 0 0 3.77-2.97A4 4 0 0 0 20 7V5a1 1 0 0 0-1-1ZM6 7V6h1v2.83A2 2 0 0 1 6 7Zm12 0a2 2 0 0 1-1 1.83V6h1v1Z"
									/>
								</svg>
							</div>
						{:else if notifStyle === 'retro'}
							<div class="retro-emblem" class:retro-emblem-platinum={isPlatinum} aria-hidden="true">
								{#if fractionText}
									<span class="retro-count">{fractionText}</span>
								{:else}
									<span>★</span>
								{/if}
							</div>
						{:else if fractionText}
							{#if notifStyle === 'accolade'}
								<div class="progress-wrap">
									<div
										class="fraction"
										class:is-medium={fractionText.length === 6}
										class:is-long={fractionText.length >= 7}
									>
										{fractionText}
									</div>
									<svg class="ring" viewBox="0 0 {RING_SIZE} {RING_SIZE}" aria-hidden="true">
										<circle class="ring-bg" cx={RING_CENTER} cy={RING_CENTER} r={RING_RADIUS} />
										<circle
											class="ring-fill"
											class:ring-fill-platinum={isPlatinum}
											cx={RING_CENTER}
											cy={RING_CENTER}
											r={RING_RADIUS}
											stroke-dasharray="{ringDash} {RING_CIRCUMFERENCE}"
										/>
									</svg>
								</div>
							{:else}
								<div class="skin-counter" class:skin-counter-platinum={isPlatinum}>
									{fractionText}
								</div>
							{/if}
						{/if}
					</div>
				</div>
			{/key}
		{/if}
	</div>
{/if}

<style>
	.notif-wrapper {
		font-family:
			'Inter',
			-apple-system,
			BlinkMacSystemFont,
			'SF Pro Display',
			'SF Pro Text',
			'Segoe UI',
			system-ui,
			sans-serif;
		-webkit-font-smoothing: antialiased;
		-moz-osx-font-smoothing: grayscale;
		font-feature-settings: 'cv02', 'cv03', 'cv04', 'cv11';
		width: 100%;
		max-width: 428px;
		display: flex;
		flex-direction: column;
		align-items: center;
		padding: 16px;
		box-sizing: border-box;
		opacity: 0;
		pointer-events: none;
		transition: opacity var(--dur-slow, 220ms) var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1));
		overflow: visible;
	}

	.notif-wrapper.visible {
		opacity: 1;
		pointer-events: auto;
	}

	.notif-wrapper.is-preview {
		padding: 16px 18px;
		pointer-events: none;
	}

	.notif-wrapper.is-progress {
		max-width: 416px;
		padding: 14px 16px;
	}

	.notif-wrapper.is-progress.is-preview {
		padding: 14px 18px;
	}

	/* =========================================================================
	   Default / Accolade Skin (Minimalist Floating Card — Normal & Platinum)
	   ========================================================================= */
	.card {
		width: 100%;
		max-width: 396px;
		position: relative;
		overflow: hidden;
		box-sizing: border-box;
		background: color-mix(in srgb, var(--bg-floating-solid, #121212) 90%, transparent);
		backdrop-filter: blur(22px) saturate(140%);
		-webkit-backdrop-filter: blur(22px) saturate(140%);
		border: 1px solid var(--border-hover, rgba(255, 255, 255, 0.14));
		border-radius: var(--radius-lg, 16px);
		box-shadow: var(--shadow-modal, 0 24px 64px rgba(0, 0, 0, 0.72));
	}

	:global([data-theme='light']) .notif-wrapper[data-skin='accolade'] .card {
		background: color-mix(in srgb, var(--bg-surface, #ffffff) 92%, transparent);
		border-color: var(--border-hover, rgba(24, 24, 27, 0.16));
		box-shadow: var(--shadow-modal, 0 24px 56px rgba(0, 0, 0, 0.18));
	}

	.notif-wrapper[data-skin='accolade'] .card:not(.progress-card)::before {
		content: '';
		position: absolute;
		inset: 0 auto 0 0;
		width: 3px;
		background: var(--notif-rarity, var(--rarity-common, #a1a1aa));
		pointer-events: none;
	}

	.notif-wrapper[data-skin='accolade'] .card-platinum {
		border-color: color-mix(
			in srgb,
			var(--gold, #eab308) 46%,
			var(--border-hover, rgba(255, 255, 255, 0.14))
		);
		box-shadow:
			0 0 0 1px color-mix(in srgb, var(--gold, #eab308) 18%, transparent),
			var(--shadow-modal, 0 24px 64px rgba(0, 0, 0, 0.72));
	}

	:global([data-theme='light']) .notif-wrapper[data-skin='accolade'] .card-platinum {
		box-shadow:
			0 0 0 1px color-mix(in srgb, var(--gold, #a16207) 22%, transparent),
			var(--shadow-modal, 0 24px 56px rgba(0, 0, 0, 0.18));
	}

	.notif-wrapper[data-skin='accolade'] .card-platinum::before {
		background: linear-gradient(
			180deg,
			var(--gold-bright, #facc15) 0%,
			var(--gold, #eab308) 50%,
			var(--gold-bright, #facc15) 100%
		);
		background-size: 100% 200%;
		animation: platinum-bar-shimmer 2.4s ease-in-out infinite;
	}

	@keyframes platinum-bar-shimmer {
		0%,
		100% {
			background-position: 0 0%;
		}
		50% {
			background-position: 0 100%;
		}
	}

	.body {
		display: flex;
		align-items: center;
		gap: 13px;
		padding: 13px 15px 13px 18px;
	}

	.icon-wrap {
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.icon,
	.icon-placeholder {
		width: 52px;
		height: 52px;
		border-radius: 10px;
		background: var(--bg-surface-elevated, #2a2a2a);
		border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.07));
		object-fit: cover;
		flex-shrink: 0;
		box-sizing: border-box;
	}

	.notif-wrapper[data-skin='accolade'] .card-platinum .icon,
	.notif-wrapper[data-skin='accolade'] .card-platinum .icon-placeholder {
		border-color: color-mix(in srgb, var(--gold, #eab308) 55%, transparent);
		box-shadow: 0 0 0 2px color-mix(in srgb, var(--gold, #eab308) 18%, transparent);
	}

	.icon-placeholder {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted, #71717a);
	}

	.info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.skin-kicker {
		display: flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		font-size: 10px;
		font-weight: 600;
		letter-spacing: 0.08em;
		line-height: 1.2;
		text-transform: uppercase;
		color: var(--text-secondary, #a1a1aa);
	}

	.kicker-text {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.kicker-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--notif-rarity, var(--rarity-common, #a1a1aa));
		flex-shrink: 0;
	}

	.kicker-dot-platinum {
		border-radius: 1.5px;
		transform: rotate(45deg);
		background: var(--gold-bright, #facc15);
	}

	:global([data-theme='light']) .notif-wrapper[data-skin='accolade'] .kicker-dot-platinum {
		background: var(--gold, #a16207);
	}

	.skin-kicker-platinum {
		color: var(--gold-bright, #facc15);
	}

	:global([data-theme='light']) .notif-wrapper[data-skin='accolade'] .skin-kicker-platinum {
		color: var(--gold, #a16207);
	}

	.name {
		font-size: 14.5px;
		font-weight: 700;
		letter-spacing: -0.015em;
		line-height: 1.25;
		color: var(--text-primary, #ffffff);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.desc {
		font-size: 12px;
		font-weight: 400;
		line-height: 1.3;
		color: var(--text-secondary, #a1a1aa);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.meta {
		display: flex;
		align-items: center;
		gap: 5px;
		min-width: 0;
		margin-top: 1px;
		font-size: 11px;
		line-height: 1.25;
		color: var(--text-muted, #71717a);
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
		overflow: hidden;
	}

	.rarity {
		font-weight: 500;
		flex-shrink: 0;
	}

	.pct {
		font-weight: 500;
		flex-shrink: 0;
		font-variant-numeric: tabular-nums;
	}

	.meta-sep {
		opacity: 0.65;
		flex-shrink: 0;
	}

	.date {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		font-variant-numeric: tabular-nums;
	}

	.progress-wrap {
		flex-shrink: 0;
		position: relative;
		width: 46px;
		height: 46px;
	}

	.fraction {
		position: absolute;
		inset: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		font-size: 10.5px;
		font-weight: 700;
		line-height: 1;
		letter-spacing: -0.01em;
		color: var(--text-primary, #ffffff);
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}

	.fraction.is-medium {
		font-size: 9.5px;
		letter-spacing: -0.02em;
	}

	.fraction.is-long {
		font-size: 8.5px;
		letter-spacing: -0.04em;
	}

	.ring {
		width: 46px;
		height: 46px;
		transform: rotate(-90deg);
		display: block;
	}

	.ring-bg {
		fill: none;
		stroke: var(--border-hover, rgba(255, 255, 255, 0.14));
		stroke-width: 3;
	}

	.ring-fill {
		fill: none;
		stroke: var(--accent, #ffffff);
		stroke-width: 3;
		stroke-linecap: round;
	}

	.ring-fill-platinum {
		stroke: var(--gold, #eab308);
	}

	/* =========================================================================
	   Compact Progress Toast (Minimalist Default)
	   ========================================================================= */
	.progress-card {
		max-width: 384px;
		padding: 12px 14px;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.progress-head {
		display: flex;
		align-items: center;
		gap: 10px;
		min-width: 0;
	}

	.progress-icon-wrap {
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.progress-icon,
	.progress-icon-fallback {
		width: 34px;
		height: 34px;
		border-radius: var(--radius-sm, 8px);
		object-fit: cover;
		background: var(--bg-surface-elevated, #2a2a2a);
		border: 1px solid var(--border-subtle, rgba(255, 255, 255, 0.07));
		color: var(--text-secondary, #a1a1aa);
		display: flex;
		align-items: center;
		justify-content: center;
		box-sizing: border-box;
	}

	.progress-title-col {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.progress-kicker {
		font-size: 9.5px;
		font-weight: 600;
		letter-spacing: 0.08em;
		line-height: 1.1;
		text-transform: uppercase;
		color: var(--text-muted, #71717a);
	}

	.progress-title {
		font-size: 13px;
		font-weight: 600;
		letter-spacing: -0.01em;
		line-height: 1.25;
		color: var(--text-primary, #ffffff);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.progress-metrics {
		display: flex;
		align-items: center;
		gap: 7px;
		flex-shrink: 0;
	}

	.progress-counter {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-secondary, #a1a1aa);
		font-variant-numeric: tabular-nums;
	}

	.milestone-badge {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 2px 7px;
		border-radius: var(--radius-pill, 999px);
		font-size: 11px;
		font-weight: 700;
		line-height: 1.25;
		font-variant-numeric: tabular-nums;
		color: var(--active-text, var(--accent-text, #1b1b1b));
		background: var(--active-bg, var(--accent, #ffffff));
	}

	.progress-track {
		width: 100%;
		height: 4px;
		border-radius: var(--radius-pill, 999px);
		background: var(--border-hover, rgba(255, 255, 255, 0.14));
		overflow: hidden;
	}

	.progress-bar {
		height: 100%;
		border-radius: inherit;
		width: var(--bar-width, 0%);
		background: var(--accent, #ffffff);
		animation: progressGrow 0.55s var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1)) both;
	}

	@keyframes progressGrow {
		from {
			width: 0%;
		}
		to {
			width: var(--bar-width, 0%);
		}
	}

	/* =========================================================================
	   Dark Console Skin Surface Defaults (immune to app light mode)
	   ========================================================================= */
	.notif-wrapper:not([data-skin='accolade']) .meta {
		color: #94a3b8;
	}

	.notif-wrapper:not([data-skin='accolade']) .progress-kicker {
		color: rgba(255, 255, 255, 0.55);
	}

	.notif-wrapper:not([data-skin='accolade']) .progress-title {
		color: #f4f4f6;
	}

	.notif-wrapper:not([data-skin='accolade']) .progress-counter {
		color: #cbd5e1;
	}

	.notif-wrapper:not([data-skin='accolade']) .progress-icon,
	.notif-wrapper:not([data-skin='accolade']) .progress-icon-fallback {
		background: rgba(255, 255, 255, 0.08);
		border-color: rgba(255, 255, 255, 0.1);
		color: #cbd5e1;
	}

	.notif-wrapper:not([data-skin='accolade']) .progress-track {
		background: rgba(255, 255, 255, 0.12);
	}

	/* =========================================================================
	   Skin: PS5 (Obsidian System Banner)
	   ========================================================================= */
	.notif-wrapper[data-skin='ps5'] .card {
		background: rgba(14, 15, 19, 0.94);
		backdrop-filter: blur(20px) saturate(135%);
		-webkit-backdrop-filter: blur(20px) saturate(135%);
		border-radius: 16px;
		border: 1px solid rgba(255, 255, 255, 0.1);
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.14),
			0 16px 36px rgba(0, 0, 0, 0.52);
	}

	.notif-wrapper[data-skin='ps5'] .card-platinum {
		border-color: rgba(203, 224, 255, 0.34);
		box-shadow:
			inset 0 1px 0 rgba(226, 239, 255, 0.28),
			0 0 0 1px rgba(186, 214, 255, 0.12),
			0 16px 38px rgba(0, 0, 0, 0.58);
	}

	.notif-wrapper[data-skin='ps5'] .body {
		padding: 13px 15px;
		gap: 13px;
	}

	.notif-wrapper[data-skin='ps5'] .icon,
	.notif-wrapper[data-skin='ps5'] .icon-placeholder {
		width: 48px;
		height: 48px;
		border-radius: 10px;
		background: rgba(255, 255, 255, 0.05);
		border: 1px solid rgba(255, 255, 255, 0.12);
		color: #a8b8d0;
	}

	.notif-wrapper[data-skin='ps5'] .card-platinum .icon,
	.notif-wrapper[data-skin='ps5'] .card-platinum .icon-placeholder {
		border-color: rgba(203, 224, 255, 0.3);
	}

	.notif-wrapper[data-skin='ps5'] .skin-kicker {
		color: #a8b8d0;
		font-weight: 600;
		letter-spacing: 0.085em;
	}

	.notif-wrapper[data-skin='ps5'] .skin-kicker-platinum {
		color: #e2efff;
	}

	.notif-wrapper[data-skin='ps5'] .name {
		font-size: 14.5px;
		font-weight: 600;
		letter-spacing: -0.015em;
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='ps5'] .desc {
		font-size: 12px;
		color: #9aa4b4;
	}

	.notif-wrapper[data-skin='ps5'] .meta {
		color: #7e8899;
	}

	.ps5-trophy {
		position: relative;
		overflow: hidden;
		width: 38px;
		height: 38px;
		border-radius: 50%;
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		background: linear-gradient(
			155deg,
			rgba(226, 232, 240, 0.18) 0%,
			rgba(100, 116, 139, 0.12) 55%,
			rgba(30, 35, 45, 0.34) 100%
		);
		border: 1px solid rgba(226, 232, 240, 0.24);
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.2),
			inset 0 -1px 2px rgba(0, 0, 0, 0.36);
		color: #dce3ee;
	}

	.ps5-trophy-platinum {
		background: linear-gradient(
			145deg,
			rgba(226, 239, 255, 0.32) 0%,
			rgba(148, 163, 184, 0.2) 50%,
			rgba(51, 65, 85, 0.38) 100%
		);
		border-color: rgba(226, 239, 255, 0.56);
		color: #f0f6ff;
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.45),
			0 0 10px rgba(186, 214, 255, 0.18);
	}

	.ps5-trophy-platinum::after {
		content: '';
		position: absolute;
		inset: -40%;
		background: linear-gradient(
			115deg,
			transparent 38%,
			rgba(255, 255, 255, 0.42) 50%,
			transparent 62%
		);
		transform: translateX(-100%);
		animation: ps5-trophy-shimmer 3.2s ease-in-out infinite;
		pointer-events: none;
	}

	@keyframes ps5-trophy-shimmer {
		0%,
		58% {
			transform: translateX(-100%);
		}
		100% {
			transform: translateX(100%);
		}
	}

	.notif-wrapper[data-skin='ps5'] .progress-card {
		border-radius: 14px;
		padding: 11px 14px 12px;
		gap: 9px;
	}

	.notif-wrapper[data-skin='ps5'] .progress-icon,
	.notif-wrapper[data-skin='ps5'] .progress-icon-fallback {
		border-radius: 8px;
		background: rgba(255, 255, 255, 0.05);
		border-color: rgba(255, 255, 255, 0.11);
		color: #a8b8d0;
	}

	.notif-wrapper[data-skin='ps5'] .progress-kicker {
		color: #a8b8d0;
	}

	.notif-wrapper[data-skin='ps5'] .progress-title {
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='ps5'] .progress-counter {
		color: #9aa4b4;
	}

	.notif-wrapper[data-skin='ps5'] .milestone-badge {
		background: rgba(96, 165, 250, 0.16);
		color: #dbeafe;
		border: 1px solid rgba(147, 197, 253, 0.3);
	}

	.notif-wrapper[data-skin='ps5'] .progress-track {
		height: 3.5px;
		background: rgba(255, 255, 255, 0.1);
	}

	.notif-wrapper[data-skin='ps5'] .progress-bar {
		background: linear-gradient(90deg, #3b82f6 0%, #60a5fa 65%, #93c5fd 100%);
	}

	/* =========================================================================
	   Skin: Xbox 360 (Modern Brushed Gunmetal Capsule)
	   ========================================================================= */
	.notif-wrapper[data-skin='xbox360'] .card {
		border-radius: 999px;
		background: linear-gradient(180deg, #2b2f35 0%, #1d2025 55%, #16181c 100%);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
		border: 1px solid rgba(255, 255, 255, 0.16);
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.18),
			inset 0 -1px 0 rgba(0, 0, 0, 0.4),
			0 14px 32px rgba(0, 0, 0, 0.56);
	}

	.notif-wrapper[data-skin='xbox360'] .card-platinum {
		border-color: rgba(250, 204, 21, 0.52);
		box-shadow:
			inset 0 1px 0 rgba(254, 240, 138, 0.28),
			0 0 0 1px rgba(234, 179, 8, 0.14),
			0 14px 34px rgba(0, 0, 0, 0.6);
	}

	.notif-wrapper[data-skin='xbox360'] .body {
		padding: 9px 18px 9px 10px;
		gap: 12px;
	}

	.xbox-orb {
		width: 44px;
		height: 44px;
		border-radius: 50%;
		flex-shrink: 0;
		background: radial-gradient(
			circle at 32% 24%,
			#4ade80 0%,
			#22c55e 28%,
			#107c10 72%,
			#0a4f0a 100%
		);
		border: 1.5px solid rgba(255, 255, 255, 0.38);
		box-shadow:
			inset 0 1.5px 3px rgba(255, 255, 255, 0.35),
			inset 0 -2px 4px rgba(0, 0, 0, 0.3),
			0 0 12px rgba(34, 197, 94, 0.32);
		color: #ffffff;
		display: flex;
		align-items: center;
		justify-content: center;
		box-sizing: border-box;
	}

	.xbox-orb-platinum {
		background: radial-gradient(
			circle at 32% 24%,
			#fef3c7 0%,
			#f59e0b 38%,
			#b45309 78%,
			#78350f 100%
		);
		border-color: rgba(254, 240, 138, 0.62);
		box-shadow:
			inset 0 1.5px 3px rgba(255, 255, 255, 0.42),
			inset 0 -2px 4px rgba(0, 0, 0, 0.28),
			0 0 14px rgba(234, 179, 8, 0.34);
	}

	.xbox-orb-sm {
		width: 32px;
		height: 32px;
		border-width: 1px;
		box-shadow:
			inset 0 1px 2px rgba(255, 255, 255, 0.3),
			0 0 8px rgba(34, 197, 94, 0.26);
	}

	.notif-wrapper[data-skin='xbox360'] .skin-kicker {
		color: #4ade80;
		font-weight: 700;
		letter-spacing: 0.08em;
	}

	.notif-wrapper[data-skin='xbox360'] .skin-kicker-platinum {
		color: #fde047;
	}

	.notif-wrapper[data-skin='xbox360'] .name {
		font-size: 14px;
		font-weight: 600;
		letter-spacing: -0.015em;
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='xbox360'] .desc {
		font-size: 11.5px;
		color: #b8c0cc;
	}

	.notif-wrapper[data-skin='xbox360'] .meta {
		color: #8c96a6;
	}

	.notif-wrapper[data-skin='xbox360'] .progress-card {
		border-radius: 22px;
		padding: 10px 16px;
		gap: 9px;
	}

	.notif-wrapper[data-skin='xbox360'] .progress-kicker {
		color: #4ade80;
		font-weight: 700;
	}

	.notif-wrapper[data-skin='xbox360'] .progress-title {
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='xbox360'] .progress-track {
		width: 100%;
		height: 4px;
		background: rgba(0, 0, 0, 0.42);
		box-shadow: inset 0 1px 1px rgba(0, 0, 0, 0.35);
	}

	.notif-wrapper[data-skin='xbox360'] .milestone-badge {
		background: rgba(16, 124, 16, 0.38);
		color: #dcfce7;
		border: 1px solid rgba(74, 222, 128, 0.45);
	}

	.notif-wrapper[data-skin='xbox360'] .progress-bar {
		background: linear-gradient(90deg, #107c10 0%, #22c55e 60%, #4ade80 100%);
	}

	/* =========================================================================
	   Skin: Steam Deck (Modern SteamOS / Big Picture Slate)
	   ========================================================================= */
	.notif-wrapper[data-skin='steamdeck'] .card {
		border-radius: 8px;
		background: rgba(23, 26, 33, 0.96);
		backdrop-filter: blur(16px);
		-webkit-backdrop-filter: blur(16px);
		border: 1px solid rgba(255, 255, 255, 0.08);
		box-shadow:
			inset 0 1px 0 rgba(255, 255, 255, 0.06),
			0 14px 32px rgba(0, 0, 0, 0.56);
	}

	.notif-wrapper[data-skin='steamdeck'] .card:not(.progress-card)::after {
		content: '';
		position: absolute;
		inset: auto 0 0 0;
		height: 2px;
		background: linear-gradient(90deg, #1a9fff 0%, #66c0f4 100%);
		pointer-events: none;
	}

	.notif-wrapper[data-skin='steamdeck'] .card-platinum {
		border-color: rgba(234, 179, 8, 0.32);
		box-shadow:
			inset 0 1px 0 rgba(254, 240, 138, 0.12),
			0 0 0 1px rgba(234, 179, 8, 0.12),
			0 14px 34px rgba(0, 0, 0, 0.6);
	}

	.notif-wrapper[data-skin='steamdeck'] .card-platinum::after {
		background: linear-gradient(90deg, #ca8a04 0%, #eab308 50%, #facc15 100%);
	}

	.notif-wrapper[data-skin='steamdeck'] .body {
		padding: 12px 14px 13px;
		gap: 12px;
	}

	.notif-wrapper[data-skin='steamdeck'] .icon,
	.notif-wrapper[data-skin='steamdeck'] .icon-placeholder {
		width: 50px;
		height: 50px;
		border-radius: 6px;
		background: #232833;
		border-color: rgba(255, 255, 255, 0.1);
		color: #94a3b8;
	}

	.notif-wrapper[data-skin='steamdeck'] .card-platinum .icon,
	.notif-wrapper[data-skin='steamdeck'] .card-platinum .icon-placeholder {
		border-color: rgba(234, 179, 8, 0.45);
	}

	.notif-wrapper[data-skin='steamdeck'] .skin-kicker {
		color: #66c0f4;
		letter-spacing: 0.08em;
	}

	.notif-wrapper[data-skin='steamdeck'] .skin-kicker-platinum {
		color: #eab308;
	}

	.notif-wrapper[data-skin='steamdeck'] .name {
		font-size: 14px;
		font-weight: 600;
		letter-spacing: -0.01em;
		color: #f1f5f9;
	}

	.notif-wrapper[data-skin='steamdeck'] .desc {
		font-size: 11.5px;
		color: #94a3b8;
	}

	.notif-wrapper[data-skin='steamdeck'] .meta {
		color: #7c8b9e;
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-card {
		border-radius: 8px;
		padding: 11px 14px 12px;
		gap: 9px;
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-icon,
	.notif-wrapper[data-skin='steamdeck'] .progress-icon-fallback {
		border-radius: 6px;
		background: #232833;
		border-color: rgba(255, 255, 255, 0.1);
		color: #94a3b8;
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-kicker {
		color: #66c0f4;
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-title {
		color: #f1f5f9;
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-counter {
		color: #94a3b8;
	}

	.notif-wrapper[data-skin='steamdeck'] .milestone-badge {
		border-radius: 5px;
		background: rgba(26, 159, 255, 0.18);
		color: #dbeafe;
		border: 1px solid rgba(102, 192, 244, 0.32);
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-track {
		border-radius: 3px;
		height: 4px;
		background: rgba(255, 255, 255, 0.1);
	}

	.notif-wrapper[data-skin='steamdeck'] .progress-bar {
		background: #1a9fff;
	}

	/* =========================================================================
	   Skin: Retro (Modern Arcade Pixel Card)
	   ========================================================================= */
	.notif-wrapper[data-skin='retro'] {
		font-family: 'Cascadia Mono', 'JetBrains Mono', 'SF Mono', 'Consolas', monospace;
	}

	.notif-wrapper[data-skin='retro'] .card {
		border-radius: 0;
		background: #0d0f18;
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
		border: 2px solid #38bdf8;
		box-shadow: 4px 4px 0 rgba(0, 0, 0, 0.72);
	}

	.notif-wrapper[data-skin='retro'] .card-platinum {
		border-color: #facc15;
		box-shadow: 4px 4px 0 rgba(0, 0, 0, 0.78);
	}

	.notif-wrapper[data-skin='retro'] .body {
		padding: 12px 14px;
		gap: 12px;
	}

	.notif-wrapper[data-skin='retro'] .icon,
	.notif-wrapper[data-skin='retro'] .icon-placeholder {
		width: 46px;
		height: 46px;
		border-radius: 0;
		image-rendering: pixelated;
		border: 2px solid rgba(255, 255, 255, 0.22);
		background: #161926;
		color: #38bdf8;
	}

	.notif-wrapper[data-skin='retro'] .card-platinum .icon,
	.notif-wrapper[data-skin='retro'] .card-platinum .icon-placeholder {
		border-color: #facc15;
		color: #facc15;
	}

	.notif-wrapper[data-skin='retro'] .skin-kicker {
		color: #38bdf8;
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.08em;
	}

	.notif-wrapper[data-skin='retro'] .skin-kicker-platinum {
		color: #facc15;
	}

	.notif-wrapper[data-skin='retro'] .name {
		font-size: 13.5px;
		font-weight: 700;
		letter-spacing: 0;
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='retro'] .card-platinum .name {
		color: #fde047;
	}

	.notif-wrapper[data-skin='retro'] .desc {
		font-size: 11px;
		color: #cbd5e1;
	}

	.notif-wrapper[data-skin='retro'] .meta {
		font-size: 10.5px;
		color: #94a3b8;
	}

	.retro-emblem {
		flex-shrink: 0;
		padding: 4px 8px;
		border: 2px solid rgba(56, 189, 248, 0.75);
		background: #141826;
		color: #e0f2fe;
		font-size: 11px;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
		line-height: 1.2;
	}

	.retro-emblem-platinum {
		border-color: #facc15;
		background: rgba(250, 204, 21, 0.12);
		color: #fde047;
	}

	.notif-wrapper[data-skin='retro'] .progress-card {
		border-radius: 0;
		padding: 10px 12px 11px;
		gap: 9px;
	}

	.notif-wrapper[data-skin='retro'] .progress-icon,
	.notif-wrapper[data-skin='retro'] .progress-icon-fallback {
		border-radius: 0;
		image-rendering: pixelated;
		border: 2px solid rgba(255, 255, 255, 0.22);
		background: #161926;
		color: #38bdf8;
	}

	.notif-wrapper[data-skin='retro'] .progress-kicker {
		color: #38bdf8;
		font-weight: 700;
	}

	.notif-wrapper[data-skin='retro'] .progress-title {
		font-size: 12.5px;
		font-weight: 700;
		color: #f8fafc;
	}

	.notif-wrapper[data-skin='retro'] .progress-counter {
		color: #cbd5e1;
	}

	.notif-wrapper[data-skin='retro'] .milestone-badge {
		border-radius: 0;
		background: #38bdf8;
		color: #0b1020;
		border: none;
		padding: 2px 6px;
		font-weight: 800;
	}

	.notif-wrapper[data-skin='retro'] .progress-track {
		border-radius: 0;
		height: 8px;
		padding: 1px;
		box-sizing: border-box;
		border: 1px solid rgba(56, 189, 248, 0.55);
		background: #141826;
	}

	.notif-wrapper[data-skin='retro'] .progress-bar {
		border-radius: 0;
		background: repeating-linear-gradient(
			90deg,
			#38bdf8 0px,
			#38bdf8 7px,
			transparent 7px,
			transparent 10px
		);
	}

	/* =========================================================================
	   Shared Right Counter Pill (Xbox 360 / Steam Deck)
	   ========================================================================= */
	.skin-counter {
		flex-shrink: 0;
		padding: 4px 10px;
		border-radius: var(--radius-pill, 999px);
		font-size: 11px;
		font-weight: 700;
		line-height: 1.2;
		font-variant-numeric: tabular-nums;
		color: #e5e7eb;
		background: rgba(255, 255, 255, 0.07);
		border: 1px solid rgba(255, 255, 255, 0.14);
	}

	.skin-counter-platinum {
		color: #fef08a;
		background: rgba(234, 179, 8, 0.14);
		border-color: rgba(250, 204, 21, 0.38);
	}

	.notif-wrapper[data-skin='steamdeck'] .skin-counter {
		border-radius: 6px;
		padding: 4px 8px;
		background: rgba(26, 159, 255, 0.14);
		border-color: rgba(102, 192, 244, 0.3);
		color: #bae6fd;
	}

	.notif-wrapper[data-skin='steamdeck'] .skin-counter-platinum {
		color: #fef08a;
		background: rgba(234, 179, 8, 0.14);
		border-color: rgba(234, 179, 8, 0.38);
	}

	/* =========================================================================
	   Entrance Slide Animations
	   ========================================================================= */
	.slide-right {
		animation: slideRight 0.4s var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1)) forwards;
	}
	.slide-left {
		animation: slideLeft 0.4s var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1)) forwards;
	}
	.slide-down {
		animation: slideDown 0.4s var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1)) forwards;
	}
	.slide-up {
		animation: slideUp 0.4s var(--ease-out, cubic-bezier(0.22, 1, 0.36, 1)) forwards;
	}

	@keyframes slideRight {
		from {
			transform: translateX(-20px);
			opacity: 0;
		}
		to {
			transform: translateX(0);
			opacity: 1;
		}
	}

	@keyframes slideLeft {
		from {
			transform: translateX(20px);
			opacity: 0;
		}
		to {
			transform: translateX(0);
			opacity: 1;
		}
	}

	@keyframes slideDown {
		from {
			transform: translateY(-20px);
			opacity: 0;
		}
		to {
			transform: translateY(0);
			opacity: 1;
		}
	}

	@keyframes slideUp {
		from {
			transform: translateY(20px);
			opacity: 0;
		}
		to {
			transform: translateY(0);
			opacity: 1;
		}
	}

	/* =========================================================================
	   Accessibility Preferences
	   ========================================================================= */
	@media (prefers-reduced-motion: reduce) {
		.notif-wrapper {
			transition-duration: 0.01ms !important;
		}

		.notif-wrapper[data-skin='accolade'] .card-platinum::before,
		.ps5-trophy-platinum::after,
		.progress-bar,
		.slide-right,
		.slide-left,
		.slide-down,
		.slide-up {
			animation: none !important;
		}

		.ps5-trophy-platinum::after {
			display: none;
		}

		.slide-right,
		.slide-left,
		.slide-down,
		.slide-up {
			opacity: 1;
			transform: none;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.notif-wrapper[data-skin='accolade'] .card {
			background: var(--bg-floating-solid, #121212);
			backdrop-filter: none !important;
			-webkit-backdrop-filter: none !important;
		}

		:global([data-theme='light']) .notif-wrapper[data-skin='accolade'] .card {
			background: var(--bg-surface, #ffffff);
		}

		.notif-wrapper[data-skin='ps5'] .card {
			background: #0e0f13;
			backdrop-filter: none !important;
			-webkit-backdrop-filter: none !important;
		}

		.notif-wrapper[data-skin='steamdeck'] .card {
			background: #171a21;
			backdrop-filter: none !important;
			-webkit-backdrop-filter: none !important;
		}
	}
</style>
