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
		size?: 'sm' | 'md';
		variant?: 'surface' | 'floating';
		ariaLabel?: string;
	}

	let {
		items,
		activeId,
		onchange,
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
		padding: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		max-width: 100%;
		overflow-x: auto;
		scrollbar-width: none;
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
		white-space: nowrap;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.is-sm .pill-btn {
		height: 28px;
		padding: 0 12px;
		font-size: 12px;
	}

	.pill-btn:hover:not(.active) {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.pill-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
	}

	.pill-count {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.pill-btn.active .pill-count {
		color: rgba(27, 27, 27, 0.65);
	}

	:global([data-theme='light']) .pill-btn.active .pill-count {
		color: rgba(255, 255, 255, 0.72);
	}

	.pill-suffix {
		font-size: 11px;
		opacity: 0.75;
	}
</style>
