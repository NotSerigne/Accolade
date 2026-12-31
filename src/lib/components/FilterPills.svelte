<script lang="ts">
	// src/lib/components/FilterPills.svelte
	export interface FilterPillItem {
		id: string;
		label: string;
		count?: number;
		suffix?: string;
	}

	interface Props {
		items: FilterPillItem[];
		activeId: string;
		onchange: (id: string) => void;
		onhover?: (id: string) => void;
		size?: 'sm' | 'md';
		variant?: 'surface' | 'floating';
		ariaLabel?: string;
	}

	let {
		items,
		activeId,
		onchange,
		onhover,
		size = 'md',
		variant = 'surface',
		ariaLabel = 'Filters'
	}: Props = $props();
</script>

<div
	class="filter-pills"
	class:is-sm={size === 'sm'}
	class:is-floating={variant === 'floating'}
	role="tablist"
	aria-label={ariaLabel}
>
	{#each items as item (item.id)}
		{@const active = activeId === item.id}
		<button
			type="button"
			role="tab"
			aria-selected={active}
			class="pill-btn"
			class:active
			onclick={() => onchange(item.id)}
			onpointerenter={() => onhover?.(item.id)}
			onfocus={() => onhover?.(item.id)}
		>
			<span class="pill-label">{item.label}</span>
			{#if item.count !== undefined}
				<span class="pill-count tabular-nums">{item.count}</span>
			{/if}
			{#if item.suffix}
				<span class="pill-suffix tabular-nums">{item.suffix}</span>
			{/if}
		</button>
	{/each}
</div>

<style>
	.filter-pills {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 5px 6px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		min-width: 0;
		max-width: 100%;
		overflow-x: auto;
		overscroll-behavior-x: contain;
		-webkit-overflow-scrolling: touch;
		scrollbar-width: none;
	}

	.filter-pills.is-sm {
		padding: 4px 5px;
	}

	.filter-pills::-webkit-scrollbar {
		display: none;
	}

	.filter-pills.is-floating {
		background: var(--bg-floating);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow: var(--shadow-floating);
	}

	.pill-btn {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 32px;
		padding: 0 14px;
		border-radius: var(--radius-pill);
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 13px;
		font-weight: 500;
		line-height: 1;
		white-space: nowrap;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.is-sm .pill-btn {
		height: 28px;
		padding: 0 12px;
		font-size: 12px;
	}

	.pill-btn:focus-visible {
		outline-offset: 1px;
	}

	.pill-btn:hover:not(.active) {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.pill-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
		box-shadow: 0 1px 4px var(--accent-glow);
	}

	.pill-count {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
		transition: color var(--dur-fast) var(--ease-out);
	}

	.pill-btn.active .pill-count {
		color: color-mix(in srgb, var(--active-text) 78%, transparent);
	}

	.pill-suffix {
		font-size: 11px;
		color: var(--text-muted);
		transition: color var(--dur-fast) var(--ease-out);
	}

	.pill-btn.active .pill-suffix {
		color: color-mix(in srgb, var(--active-text) 78%, transparent);
	}

	@media (prefers-reduced-motion: reduce) {
		.pill-btn,
		.pill-count,
		.pill-suffix {
			transition: none;
		}
	}
</style>
