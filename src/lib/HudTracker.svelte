<script lang="ts">
	// src/lib/HudTracker.svelte
	import { i18n } from '$lib/stores/i18n.js';
	import {
		getRarityCssVar,
		getRarityTier7,
		normalizeAchievementTags,
		formatRemainingTimeHours,
		type AchievementTagKey
	} from '$lib/stores/Games.js';

	const TAG_I18N_KEYS: Record<
		AchievementTagKey,
		'game.tag.missable' | 'game.tag.multi' | 'game.tag.ngplus' | 'game.tag.buggy'
	> = {
		missable: 'game.tag.missable',
		multi: 'game.tag.multi',
		ngplus: 'game.tag.ngplus',
		buggy: 'game.tag.buggy'
	};

	interface HudAchievement {
		key: string;
		name: string;
		desc: string;
		icon: string;
		icon_gray: string;
		unlocked: boolean;
		unlocked_time: number | null;
		progress?: number | null;
		max_progress?: number | null;
		rarity?: number | string | null;
		completionpercentage?: string | number | null;
		pinned?: boolean;
		note?: string | null;
		tags?: string[];
	}

	let {
		visible = false,
		gameName = '',
		achievements = [],
		totalCount = undefined,
		unlockedCount = undefined,
		pinnedKeys = [],
		remainingHours = null
	} = $props<{
		visible: boolean;
		gameName: string;
		achievements: HudAchievement[];
		totalCount?: number;
		unlockedCount?: number;
		pinnedKeys?: string[];
		remainingHours?: number | null;
	}>();

	let pinnedSet = $derived(new Set(pinnedKeys.map((k: string) => k.trim().toLowerCase())));

	let effectiveTotal = $derived(totalCount ?? achievements.length);
	let effectiveUnlocked = $derived(
		unlockedCount ??
			achievements.filter((a: HudAchievement) => a.unlocked || Boolean(a.unlocked_time)).length
	);
	let overallPct = $derived(
		effectiveTotal > 0 ? Math.min(100, Math.round((effectiveUnlocked / effectiveTotal) * 100)) : 0
	);
	let isComplete = $derived(effectiveTotal > 0 && overallPct >= 100);

	function fmt(n: number): string {
		return Number.isInteger(n) ? String(n) : n.toFixed(1);
	}

	function getRarityPct(ach: HudAchievement): number | null {
		const raw =
			ach.completionpercentage !== undefined &&
			ach.completionpercentage !== null &&
			ach.completionpercentage !== ''
				? ach.completionpercentage
				: ach.rarity;
		if (raw === undefined || raw === null || raw === '') return null;
		const n = typeof raw === 'number' ? raw : parseFloat(String(raw).replace(',', '.'));
		return Number.isFinite(n) ? n : null;
	}
</script>

{#if visible}
	<div class="hud-tracker" class:is-complete={isComplete} role="status" aria-live="polite">
		<div class="hud-header">
			<span class="hud-dot" aria-hidden="true"></span>
			<div class="hud-title-group">
				<span class="hud-subtitle">{$i18n.t('hud.trackerTitle')}</span>
				<span class="hud-title">{gameName || $i18n.t('hud.title')}</span>
			</div>
			<span class="hud-count tabular-nums">{effectiveUnlocked} / {effectiveTotal}</span>
		</div>

		<div class="hud-progress-section">
			<div class="hud-progress-track">
				<div class="hud-progress-fill" style:width="{overallPct}%"></div>
			</div>
			<span class="hud-progress-pct tabular-nums">{overallPct}%</span>
		</div>

		{#if remainingHours !== null && remainingHours !== undefined && overallPct < 100}
			<div class="hud-remaining-time">
				<svg
					class="hud-time-icon"
					width="11"
					height="11"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<circle cx="12" cy="12" r="9" />
					<polyline points="12 7 12 12 15 14" />
				</svg>
				<span class="tabular-nums">
					{$i18n.t('objectives.remainingTimeBadge', {
						time: formatRemainingTimeHours(remainingHours)
					})}
				</span>
			</div>
		{/if}

		{#if achievements.length === 0}
			<div class="hud-empty">{$i18n.t('hud.empty')}</div>
		{:else}
			<div class="hud-list">
				{#each achievements as ach (ach.key)}
					{@const unlocked = ach.unlocked || Boolean(ach.unlocked_time)}
					{@const hasProg = Boolean(ach.max_progress && ach.max_progress > 0)}
					{@const cur = ach.progress ?? 0}
					{@const max = ach.max_progress ?? 0}
					{@const pct = hasProg
						? Math.min(Math.max((cur / max) * 100, 0), 100)
						: unlocked
							? 100
							: 0}
					{@const icon = !unlocked && ach.icon_gray ? ach.icon_gray : ach.icon}
					{@const isPinned = Boolean(ach.pinned) || pinnedSet.has(ach.key.trim().toLowerCase())}
					{@const rarityPct = getRarityPct(ach)}
					{@const rarityColor =
						rarityPct !== null ? getRarityCssVar(getRarityTier7(rarityPct)) : null}
					{@const achTags = normalizeAchievementTags(ach.tags)}
					{@const noteText = ach.note?.trim() ?? ''}
					<div class="ach-row" class:done={unlocked}>
						{#if icon}
							<img class="hud-icon" src={icon} alt="" loading="lazy" decoding="async" />
						{:else}
							<div class="hud-icon placeholder">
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
									<path
										d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55.47.98.97 1.21C11.47 18.44 12 19 12 19s.53-.56 1.03-.79c.5-.23.97-.66.97-1.21v-2.34M7 2h10a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z"
									/>
								</svg>
							</div>
						{/if}
						<div class="hud-info">
							<div class="hud-row">
								<span class="hud-name">{ach.name || ach.key}</span>
								<div class="hud-badges">
									{#if isPinned}
										<span
											class="hud-pin-badge"
											title={$i18n.t('hud.pinned')}
											aria-label={$i18n.t('hud.pinned')}
										>
											<svg
												width="10"
												height="10"
												viewBox="0 0 24 24"
												fill="currentColor"
												stroke="currentColor"
												stroke-width="2"
												stroke-linecap="round"
												stroke-linejoin="round"
												aria-hidden="true"
											>
												<line x1="12" y1="17" x2="12" y2="22" />
												<path
													d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
												/>
											</svg>
										</span>
									{/if}
									{#if rarityPct !== null && rarityPct < 100 && rarityColor}
										<span class="hud-rarity tabular-nums">
											<span class="hud-rarity-dot" style:background={rarityColor} aria-hidden="true"
											></span>
											<span>{rarityPct.toFixed(1)}%</span>
										</span>
									{/if}
									{#if unlocked}
										<span
											class="hud-tag done"
											title={$i18n.t('hud.completed')}
											aria-label={$i18n.t('hud.completed')}
										>
											<svg
												width="10"
												height="10"
												viewBox="0 0 24 24"
												fill="none"
												stroke="currentColor"
												stroke-width="3"
												stroke-linecap="round"
												stroke-linejoin="round"
												aria-hidden="true"
											>
												<polyline points="20 6 9 17 4 12" />
											</svg>
										</span>
									{:else if hasProg}
										<span class="hud-tag tabular-nums" title={$i18n.t('hud.inProgress')}>
											{fmt(cur)}/{fmt(max)}
										</span>
									{/if}
								</div>
							</div>
							{#if ach.desc}
								<div class="hud-desc">{ach.desc}</div>
							{/if}
							{#if achTags.length > 0}
								<div class="hud-tags-row">
									{#each achTags as tag (tag)}
										<span class="hud-marker-badge" data-tag={tag}>
											{$i18n.t(TAG_I18N_KEYS[tag])}
										</span>
									{/each}
								</div>
							{/if}
							{#if noteText}
								<div class="hud-note" title={noteText}>
									<svg
										class="hud-note-icon"
										viewBox="0 0 16 16"
										fill="none"
										stroke="currentColor"
										stroke-width="1.5"
										stroke-linecap="round"
										stroke-linejoin="round"
										aria-hidden="true"
									>
										<path
											d="M10.5 2.5H4a1.5 1.5 0 0 0-1.5 1.5v8A1.5 1.5 0 0 0 4 13.5h8a1.5 1.5 0 0 0 1.5-1.5V5.5Z"
										/>
										<path d="M10 2.5V6h3.5" />
										<path d="M5.5 8.5h5M5.5 11h3.5" />
									</svg>
									<span class="hud-note-text">{noteText}</span>
								</div>
							{/if}
							{#if hasProg && !unlocked}
								<div class="hud-bar">
									<div class="hud-bar-fill" style:width="{pct}%"></div>
								</div>
							{/if}
						</div>
					</div>
				{/each}
			</div>
		{/if}
	</div>
{/if}

<style>
	.hud-tracker {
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
		width: 348px;
		max-width: calc(100% - 16px);
		margin: 8px;
		background: color-mix(in srgb, var(--bg-floating-solid) 88%, transparent);
		backdrop-filter: blur(20px) saturate(135%);
		-webkit-backdrop-filter: blur(20px) saturate(135%);
		border: 1px solid var(--border-hover);
		border-radius: var(--radius-lg);
		padding: 12px 14px;
		color: var(--text-primary);
		box-shadow: var(--shadow-modal);
		pointer-events: none;
		animation: hudEnter var(--dur-slow) var(--ease-out) forwards;
	}

	@keyframes hudEnter {
		0% {
			opacity: 0;
			transform: translateY(-6px) scale(0.975);
		}
		100% {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	.tabular-nums {
		font-variant-numeric: tabular-nums;
	}

	.hud-header {
		display: flex;
		align-items: center;
		gap: 9px;
		padding-bottom: 10px;
		border-bottom: 1px solid var(--border-subtle);
	}

	.hud-dot {
		width: 6px;
		height: 6px;
		border-radius: var(--radius-pill);
		background: var(--accent);
		flex-shrink: 0;
	}

	.hud-tracker.is-complete .hud-dot {
		background: var(--gold);
	}

	.hud-title-group {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 1px;
	}

	.hud-subtitle {
		font-size: 10px;
		font-weight: 600;
		letter-spacing: 0.08em;
		text-transform: uppercase;
		color: var(--text-muted);
		line-height: 1.25;
	}

	.hud-title {
		font-size: 13.5px;
		font-weight: 600;
		letter-spacing: -0.01em;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		line-height: 1.3;
	}

	.hud-count {
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		font-size: 11px;
		font-weight: 600;
		line-height: 1.4;
		flex-shrink: 0;
	}

	.hud-progress-section {
		display: flex;
		align-items: center;
		gap: 10px;
		margin: 10px 0;
	}

	.hud-progress-track {
		flex: 1;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.hud-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.hud-tracker.is-complete .hud-progress-fill {
		background: var(--gold);
	}

	.hud-progress-pct {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-secondary);
		min-width: 32px;
		text-align: right;
	}

	.hud-remaining-time {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		max-width: 100%;
		margin: -2px 0 10px;
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		font-size: 11px;
		font-weight: 500;
		color: var(--text-secondary);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		line-height: 1.35;
	}

	.hud-time-icon {
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.hud-empty {
		font-size: 12px;
		color: var(--text-secondary);
		padding: 6px 2px;
	}

	.hud-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.ach-row {
		display: flex;
		align-items: flex-start;
		gap: 10px;
		padding: 8px 10px;
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
	}

	.ach-row.done {
		opacity: 0.65;
	}

	.hud-icon {
		width: 34px;
		height: 34px;
		border-radius: var(--radius-sm);
		object-fit: cover;
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		color: var(--text-muted);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		margin-top: 1px;
	}

	.hud-info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.hud-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 6px;
		min-width: 0;
	}

	.hud-name {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		line-height: 1.35;
	}

	.hud-badges {
		display: flex;
		align-items: center;
		gap: 5px;
		flex-shrink: 0;
	}

	.hud-pin-badge {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 16px;
		height: 16px;
		border-radius: 5px;
		color: var(--accent);
		background: var(--accent-soft);
	}

	.hud-rarity {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: 10.5px;
		font-weight: 500;
		color: var(--text-secondary);
		line-height: 1.35;
		white-space: nowrap;
	}

	.hud-rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.hud-tag {
		font-size: 10px;
		font-weight: 600;
		color: var(--accent);
		background: var(--accent-soft);
		border: 1px solid var(--accent-border);
		padding: 1px 6px;
		border-radius: var(--radius-pill);
		line-height: 1.35;
		flex-shrink: 0;
	}

	.hud-tag.done {
		color: var(--status-ok);
		background: color-mix(in srgb, var(--status-ok) 14%, transparent);
		border-color: color-mix(in srgb, var(--status-ok) 30%, transparent);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 18px;
		height: 18px;
		padding: 0;
	}

	.hud-desc {
		font-size: 11px;
		color: var(--text-secondary);
		line-height: 1.35;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.hud-tags-row {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
		margin-top: 1px;
	}

	.hud-marker-badge {
		display: inline-flex;
		align-items: center;
		padding: 1px 7px;
		border-radius: var(--radius-pill);
		font-size: 10.5px;
		font-weight: 500;
		line-height: 1.35;
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
	}

	.hud-note {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		width: fit-content;
		max-width: 100%;
		margin-top: 1px;
		padding: 2px 7px;
		border-radius: 6px;
		font-size: 10.5px;
		line-height: 1.35;
		color: var(--text-secondary);
		background: var(--bg-floating-solid);
		min-width: 0;
	}

	.hud-note-icon {
		width: 11px;
		height: 11px;
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.hud-note-text {
		min-width: 0;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.hud-bar {
		height: 3px;
		background: var(--bg-floating-solid);
		border-radius: var(--radius-pill);
		overflow: hidden;
		margin-top: 2px;
	}

	.hud-bar-fill {
		height: 100%;
		background: var(--accent);
		border-radius: var(--radius-pill);
		transition: width var(--dur-slow) var(--ease-out);
	}

	@media (prefers-reduced-motion: reduce) {
		.hud-tracker {
			animation: none;
		}

		.hud-progress-fill,
		.hud-bar-fill {
			transition: none;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.hud-tracker {
			background: var(--bg-floating-solid);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}
	}
</style>
