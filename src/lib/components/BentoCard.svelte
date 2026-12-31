<script lang="ts">
	// src/lib/components/BentoCard.svelte
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		subtitle?: string;
		padding?: 'sm' | 'md' | 'lg';
		headerRight?: Snippet;
		children: Snippet;
		class?: string;
	}

	let {
		title,
		subtitle,
		padding = 'md',
		headerRight,
		children,
		class: className = ''
	}: Props = $props();
</script>

<section class="bento-card pad-{padding} {className}">
	{#if title || subtitle || headerRight}
		<header class="bento-header">
			<div class="bento-headings">
				{#if title}
					<h2 class="bento-title">{title}</h2>
				{/if}
				{#if subtitle}
					<p class="bento-subtitle">{subtitle}</p>
				{/if}
			</div>
			{#if headerRight}
				<div class="bento-header-right">
					{@render headerRight()}
				</div>
			{/if}
		</header>
	{/if}
	<div class="bento-body">
		{@render children()}
	</div>
</section>

<style>
	.bento-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		display: flex;
		flex-direction: column;
		min-width: 0;
		overflow: visible;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.bento-card:hover {
		border-color: var(--border-hover);
	}

	.pad-sm {
		padding: 16px;
		gap: 12px;
	}

	.pad-md {
		padding: 20px 22px;
		gap: 16px;
	}

	.pad-lg {
		padding: 24px 28px;
		gap: 20px;
	}

	.bento-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
		min-width: 0;
	}

	.bento-headings {
		display: flex;
		flex-direction: column;
		gap: 2px;
		flex: 1;
		min-width: 0;
	}

	.bento-title {
		font-size: 14px;
		font-weight: 600;
		line-height: 1.3;
		letter-spacing: -0.01em;
		color: var(--text-primary);
		margin: 0;
		overflow-wrap: anywhere;
	}

	.bento-subtitle {
		font-size: 12px;
		line-height: 1.4;
		color: var(--text-muted);
		margin: 0;
		overflow-wrap: anywhere;
	}

	.bento-header-right {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 8px;
		min-width: 0;
		max-width: 100%;
		flex-shrink: 0;
	}

	.bento-body {
		display: flex;
		flex-direction: column;
		min-width: 0;
		flex: 1;
	}

	@media (prefers-reduced-motion: reduce) {
		.bento-card {
			transition: none;
		}
	}
</style>
