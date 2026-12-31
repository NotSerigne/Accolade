<script lang="ts">
	// src/lib/UpdateNotice.svelte
	import { updateState, installUpdate, dismissUpdate } from '$lib/stores/update.js';
	import { i18n } from '$lib/stores/i18n.js';

	let visible = $derived(
		!$updateState.dismissed &&
			($updateState.status === 'available' ||
				$updateState.status === 'downloading' ||
				$updateState.status === 'ready' ||
				$updateState.status === 'error')
	);

	let clampedProgress = $derived(Math.max(0, Math.min(100, $updateState.progress ?? 0)));
</script>

{#if visible}
	<div class="update-toast" role="status">
		<div class="update-icon" aria-hidden="true">
			<svg
				width="16"
				height="16"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2"
			>
				<path d="M21 12a9 9 0 1 1-3-6.7" />
				<polyline points="21 3 21 9 15 9" />
			</svg>
		</div>
		<div class="update-body">
			{#if $updateState.status === 'available'}
				<p class="update-title">
					{$i18n.t('update.available', { version: $updateState.version ?? '' })}
				</p>
				{#if $updateState.notes}
					<p class="update-notes">{$updateState.notes}</p>
				{/if}
				<div class="update-actions">
					<button type="button" class="update-btn primary" onclick={installUpdate}>
						{$i18n.t('update.updateNow')}
					</button>
					<button type="button" class="update-btn ghost" onclick={dismissUpdate}>
						{$i18n.t('update.later')}
					</button>
				</div>
			{:else if $updateState.status === 'downloading'}
				<p class="update-title">{$i18n.t('update.downloading')}</p>
				<div
					class="update-progress-track"
					role="progressbar"
					aria-valuenow={Math.round(clampedProgress)}
					aria-valuemin={0}
					aria-valuemax={100}
				>
					<div class="update-progress-fill" style:width="{clampedProgress}%"></div>
				</div>
			{:else if $updateState.status === 'ready'}
				<p class="update-title">{$i18n.t('update.ready')}</p>
			{:else if $updateState.status === 'error'}
				<p class="update-title error">{$i18n.t('update.error')}</p>
				<div class="update-actions">
					<button type="button" class="update-btn ghost" onclick={dismissUpdate}>
						{$i18n.t('button.close')}
					</button>
				</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	.update-toast {
		position: fixed;
		right: 20px;
		bottom: 20px;
		z-index: 2000;
		display: flex;
		gap: 12px;
		align-items: flex-start;
		max-width: 340px;
		padding: 16px;
		background: var(--bg-floating);
		backdrop-filter: blur(18px) saturate(140%);
		-webkit-backdrop-filter: blur(18px) saturate(140%);
		border: 1px solid var(--border-hover);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-modal);
		animation: update-slide-in var(--dur-slow) var(--ease-out);
	}

	@keyframes update-slide-in {
		from {
			opacity: 0;
			transform: translateY(10px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	.update-icon {
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 32px;
		height: 32px;
		border-radius: 50%;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
	}

	.update-body {
		flex: 1;
		min-width: 0;
	}

	.update-title {
		margin: 0;
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		font-variant-numeric: tabular-nums;
	}

	.update-title.error {
		color: var(--status-err);
	}

	.update-notes {
		margin: 6px 0 0;
		font-size: 12px;
		line-height: 1.45;
		color: var(--text-secondary);
		font-variant-numeric: tabular-nums;
		max-height: 80px;
		overflow-y: auto;
		white-space: pre-line;
	}

	.update-actions {
		display: flex;
		gap: 8px;
		margin-top: 12px;
	}

	.update-btn {
		height: 32px;
		border: none;
		border-radius: var(--radius-pill);
		padding: 0 14px;
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background var(--dur-med) var(--ease-out),
			color var(--dur-med) var(--ease-out),
			opacity var(--dur-med) var(--ease-out);
	}

	.update-btn.primary {
		background: var(--active-bg);
		color: var(--active-text);
	}

	.update-btn.primary:hover {
		opacity: 0.9;
	}

	.update-btn.ghost {
		background: transparent;
		color: var(--text-secondary);
	}

	.update-btn.ghost:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.update-progress-track {
		margin-top: 10px;
		height: 4px;
		border-radius: var(--radius-pill);
		background: var(--border-hover);
		overflow: hidden;
	}

	.update-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	@media (prefers-reduced-motion: reduce) {
		.update-toast {
			animation: none;
		}

		.update-btn,
		.update-progress-fill {
			transition-duration: 0.01ms;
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
