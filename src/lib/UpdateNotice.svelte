<script lang="ts">
	// src/lib/UpdateNotice.svelte
	import { updateState, installUpdate, dismissUpdate, retryUpdate } from '$lib/stores/update.js';
	import { i18n } from '$lib/stores/i18n.js';

	let visible = $derived(
		!$updateState.dismissed &&
			($updateState.status === 'available' ||
				$updateState.status === 'downloading' ||
				$updateState.status === 'ready' ||
				$updateState.status === 'error')
	);

	let isIndeterminate = $derived(
		$updateState.status === 'downloading' && $updateState.progress === null
	);

	let clampedProgress = $derived(
		$updateState.status === 'ready' ? 100 : Math.max(0, Math.min(100, $updateState.progress ?? 0))
	);

	let versionTag = $derived(
		$updateState.version
			? $updateState.version.startsWith('v')
				? $updateState.version
				: `v${$updateState.version}`
			: ''
	);

	let canDismiss = $derived($updateState.status === 'available' || $updateState.status === 'error');
</script>

{#if visible}
	<div
		class="update-toast"
		class:is-downloading={$updateState.status === 'downloading'}
		class:is-ready={$updateState.status === 'ready'}
		class:is-error={$updateState.status === 'error'}
		role={$updateState.status === 'error' ? 'alert' : 'status'}
		aria-live="polite"
	>
		<div class="update-header">
			<div class="update-kicker">
				<span class="status-dot" aria-hidden="true"></span>
				<span>{$i18n.t('update.kicker')}</span>
			</div>
			<div class="update-header-right">
				{#if versionTag}
					<span class="version-pill tabular-nums">{versionTag}</span>
				{/if}
				{#if canDismiss}
					<button
						type="button"
						class="update-close"
						aria-label={$i18n.t('button.close')}
						onclick={dismissUpdate}
					>
						<svg
							width="12"
							height="12"
							viewBox="0 0 12 12"
							fill="none"
							stroke="currentColor"
							stroke-width="1.6"
							stroke-linecap="round"
							aria-hidden="true"
						>
							<line x1="2.5" y1="2.5" x2="9.5" y2="9.5" />
							<line x1="9.5" y1="2.5" x2="2.5" y2="9.5" />
						</svg>
					</button>
				{/if}
			</div>
		</div>

		<div class="update-main">
			<div class="update-icon" aria-hidden="true">
				{#if $updateState.status === 'available'}
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					>
						<path d="M12 3v12" />
						<polyline points="7 10 12 15 17 10" />
						<path d="M5 20h14" />
					</svg>
				{:else if $updateState.status === 'downloading'}
					<svg
						class="spin-icon"
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					>
						<path d="M21 12a9 9 0 1 1-6.219-8.56" />
					</svg>
				{:else if $updateState.status === 'ready'}
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.2"
						stroke-linecap="round"
						stroke-linejoin="round"
					>
						<polyline points="20 6 9 17 4 12" />
					</svg>
				{:else}
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
					>
						<circle cx="12" cy="12" r="9" />
						<line x1="12" y1="8" x2="12" y2="12" />
						<line x1="12" y1="16" x2="12.01" y2="16" />
					</svg>
				{/if}
			</div>

			<div class="update-copy">
				{#if $updateState.status === 'available'}
					<p class="update-title">{$i18n.t('update.newVersionReady')}</p>
				{:else if $updateState.status === 'downloading'}
					<div class="update-title-row">
						<p class="update-title">{$i18n.t('update.downloading')}</p>
						{#if !isIndeterminate}
							<span class="update-pct tabular-nums">{Math.round(clampedProgress)}%</span>
						{/if}
					</div>
				{:else if $updateState.status === 'ready'}
					<p class="update-title">{$i18n.t('update.ready')}</p>
				{:else if $updateState.status === 'error'}
					<p class="update-title is-error">{$i18n.t('update.error')}</p>
					{#if $updateState.error}
						<p class="update-error-detail" title={$updateState.error}>{$updateState.error}</p>
					{/if}
				{/if}
			</div>
		</div>

		{#if $updateState.status === 'available' && $updateState.notes}
			<div class="update-notes-box">
				<div class="update-notes-label">{$i18n.t('update.notesTitle')}</div>
				<p class="update-notes">{$updateState.notes}</p>
			</div>
		{/if}

		{#if $updateState.status === 'downloading' || $updateState.status === 'ready'}
			<div
				class="update-progress-track"
				role="progressbar"
				aria-valuemin={0}
				aria-valuemax={100}
				aria-valuenow={isIndeterminate ? undefined : Math.round(clampedProgress)}
			>
				<div
					class="update-progress-fill"
					class:indeterminate={isIndeterminate}
					class:is-ready={$updateState.status === 'ready'}
					style:width={isIndeterminate ? undefined : `${clampedProgress}%`}
				></div>
			</div>
		{/if}

		{#if $updateState.status === 'available'}
			<div class="update-actions">
				<button type="button" class="update-btn primary" onclick={installUpdate}>
					<svg
						width="14"
						height="14"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2.2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<path d="M12 3v12" />
						<polyline points="7 10 12 15 17 10" />
						<path d="M5 20h14" />
					</svg>
					<span>{$i18n.t('update.updateNow')}</span>
				</button>
				<button type="button" class="update-btn ghost" onclick={dismissUpdate}>
					{$i18n.t('update.later')}
				</button>
			</div>
		{:else if $updateState.status === 'error'}
			<div class="update-actions">
				<button type="button" class="update-btn primary" onclick={retryUpdate}>
					{$i18n.t('update.retry')}
				</button>
				<button type="button" class="update-btn ghost" onclick={dismissUpdate}>
					{$i18n.t('button.close')}
				</button>
			</div>
		{/if}
	</div>
{/if}

<style>
	.update-toast {
		position: fixed;
		right: 20px;
		bottom: 20px;
		z-index: 2000;
		width: min(368px, calc(100vw - 32px));
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 14px 16px 14px 19px;
		overflow: hidden;
		background: color-mix(in srgb, var(--bg-floating-solid) 90%, transparent);
		backdrop-filter: blur(22px) saturate(140%);
		-webkit-backdrop-filter: blur(22px) saturate(140%);
		border: 1px solid var(--border-hover);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-modal);
		animation: update-enter var(--dur-slow) var(--ease-spring) both;
	}

	.update-toast::before {
		content: '';
		position: absolute;
		inset: 0 auto 0 0;
		width: 3px;
		background: var(--accent);
		pointer-events: none;
	}

	.update-toast.is-ready::before {
		background: var(--status-ok);
	}

	.update-toast.is-error::before {
		background: var(--status-err);
	}

	:global([data-theme='light']) .update-toast {
		background: color-mix(in srgb, var(--bg-surface) 92%, transparent);
	}

	@keyframes update-enter {
		from {
			opacity: 0;
			transform: translateY(12px) scale(0.97);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.update-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		min-height: 22px;
	}

	.update-kicker {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 10px;
		font-weight: 600;
		letter-spacing: 0.08em;
		line-height: 1.2;
		text-transform: uppercase;
		color: var(--text-secondary);
		min-width: 0;
	}

	.status-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
	}

	.update-toast.is-downloading .status-dot {
		animation: status-pulse 1.5s var(--ease-out) infinite;
	}

	.update-toast.is-ready .status-dot {
		background: var(--status-ok);
	}

	.update-toast.is-error .status-dot {
		background: var(--status-err);
	}

	@keyframes status-pulse {
		0%,
		100% {
			opacity: 1;
			transform: scale(1);
		}
		50% {
			opacity: 0.4;
			transform: scale(0.85);
		}
	}

	.update-header-right {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		flex-shrink: 0;
	}

	.version-pill {
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		padding: 2px 8px;
		border-radius: var(--radius-pill);
		font-size: 11px;
		font-weight: 600;
		line-height: 1.35;
	}

	.update-close {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-muted);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	.update-close:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.update-main {
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.update-icon {
		flex-shrink: 0;
		width: 36px;
		height: 36px;
		border-radius: 10px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.update-toast.is-ready .update-icon {
		border-color: color-mix(in srgb, var(--status-ok) 40%, var(--border-subtle));
		color: var(--status-ok);
	}

	.update-toast.is-error .update-icon {
		border-color: color-mix(in srgb, var(--status-err) 40%, var(--border-subtle));
		color: var(--status-err);
	}

	.spin-icon {
		animation: update-spin 0.9s linear infinite;
	}

	@keyframes update-spin {
		from {
			transform: rotate(0deg);
		}
		to {
			transform: rotate(360deg);
		}
	}

	.update-copy {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.update-title-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.update-title {
		margin: 0;
		font-size: 13.5px;
		font-weight: 600;
		letter-spacing: -0.01em;
		line-height: 1.3;
		color: var(--text-primary);
	}

	.update-title.is-error {
		color: var(--status-err);
	}

	.update-pct {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.update-error-detail {
		margin: 0;
		font-size: 11.5px;
		line-height: 1.35;
		color: var(--text-secondary);
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
		overflow-wrap: anywhere;
	}

	.update-notes-box {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: 10px;
		padding: 9px 11px;
		display: flex;
		flex-direction: column;
		gap: 5px;
	}

	:global([data-theme='light']) .update-notes-box {
		background: var(--bg-base);
	}

	.update-notes-label {
		font-size: 10px;
		font-weight: 600;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--text-muted);
		line-height: 1.2;
	}

	.update-notes {
		margin: 0;
		font-size: 12px;
		line-height: 1.45;
		color: var(--text-secondary);
		font-variant-numeric: tabular-nums;
		max-height: 88px;
		overflow-y: auto;
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.update-progress-track {
		position: relative;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.update-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.update-progress-fill.is-ready {
		background: var(--status-ok);
	}

	.update-progress-fill.indeterminate {
		position: absolute;
		top: 0;
		left: 0;
		width: 38%;
		animation: update-indeterminate 1.4s var(--ease-out) infinite;
	}

	@keyframes update-indeterminate {
		0% {
			transform: translateX(-110%);
		}
		100% {
			transform: translateX(300%);
		}
	}

	.update-actions {
		display: flex;
		align-items: center;
		gap: 8px;
	}

	.update-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		height: 32px;
		border: none;
		border-radius: var(--radius-pill);
		padding: 0 14px;
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background var(--dur-med) var(--ease-out),
			color var(--dur-med) var(--ease-out),
			opacity var(--dur-med) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.update-btn.primary {
		background: var(--active-bg);
		color: var(--active-text);
	}

	.update-btn.primary:hover {
		opacity: 0.92;
		transform: translateY(-1px);
		box-shadow: 0 4px 14px var(--accent-glow);
	}

	.update-btn.ghost {
		background: transparent;
		color: var(--text-secondary);
	}

	.update-btn.ghost:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	@media (prefers-reduced-motion: reduce) {
		.update-toast,
		.update-toast.is-downloading .status-dot,
		.spin-icon,
		.update-progress-fill.indeterminate {
			animation: none;
		}

		.update-progress-fill.indeterminate {
			width: 100%;
			opacity: 0.6;
			transform: none;
		}

		.update-btn,
		.update-close,
		.update-progress-fill {
			transition-duration: 0.01ms;
		}

		.update-btn.primary:hover {
			transform: none;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.update-toast {
			background: var(--bg-floating-solid);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}

		:global([data-theme='light']) .update-toast {
			background: var(--bg-surface);
		}
	}
</style>
