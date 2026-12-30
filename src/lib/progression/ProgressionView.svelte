<script module lang="ts">
	import type { Component } from 'svelte';

	export type ProgressionTab = 'overview' | 'activity' | 'objectives' | 'journal' | 'compare';

	const TAB_LOADERS: Record<ProgressionTab, () => Promise<{ default: Component }>> = {
		overview: () => import('./OverviewTab.svelte'),
		activity: () => import('./ActivityTab.svelte'),
		objectives: () => import('./ObjectivesTab.svelte'),
		journal: () => import('./JournalTab.svelte'),
		compare: () => import('./CompareTab.svelte')
	};

	const tabComponentCache: Partial<Record<ProgressionTab, Component>> = {};
	const tabLoadPromises: Partial<Record<ProgressionTab, Promise<Component>>> = {};
</script>

<script lang="ts">
	// src/lib/progression/ProgressionView.svelte
	import { onMount } from 'svelte';
	import { SvelteURLSearchParams } from 'svelte/reactivity';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import { i18n } from '$lib/stores/i18n.js';
	import { formatMediumDate } from '$lib/utils/dateFormat.js';

	interface Props {
		initialTab?: ProgressionTab;
	}

	let { initialTab = 'overview' }: Props = $props();

	const VALID_TABS: readonly ProgressionTab[] = [
		'overview',
		'activity',
		'objectives',
		'journal',
		'compare'
	];

	function parseTab(raw: string | null): ProgressionTab | null {
		if (!raw) return null;
		const normalized = raw.trim().toLowerCase();
		return (VALID_TABS as readonly string[]).includes(normalized)
			? (normalized as ProgressionTab)
			: null;
	}

	let userTab = $state<ProgressionTab | null>(null);
	let lastInitialTab = $state<ProgressionTab | null>(null);
	let activeTab = $derived<ProgressionTab>(userTab ?? initialTab);
	let loadedTabs = $state<Partial<Record<ProgressionTab, Component>>>({ ...tabComponentCache });

	function loadTab(tab: ProgressionTab): Promise<Component> {
		const cached = tabComponentCache[tab];
		if (cached) {
			if (!loadedTabs[tab]) loadedTabs[tab] = cached;
			return Promise.resolve(cached);
		}
		const pending = tabLoadPromises[tab];
		if (pending) return pending;
		const promise = TAB_LOADERS[tab]()
			.then((mod) => {
				tabComponentCache[tab] = mod.default;
				loadedTabs[tab] = mod.default;
				return mod.default;
			})
			.finally(() => {
				delete tabLoadPromises[tab];
			});
		tabLoadPromises[tab] = promise;
		return promise;
	}

	$effect(() => {
		if (lastInitialTab !== null && lastInitialTab !== initialTab) {
			userTab = null;
		}
		lastInitialTab = initialTab;
	});

	$effect(() => {
		void loadTab(activeTab);
	});

	let ActiveComp = $derived<Component | null>(
		loadedTabs[activeTab] ?? tabComponentCache[activeTab] ?? null
	);

	onMount(() => {
		if (typeof window === 'undefined') return;
		const params = new SvelteURLSearchParams(window.location.search);
		const parsed = parseTab(params.get('tab'));
		if (parsed) {
			userTab = parsed;
		}
	});

	let tabItems = $derived<FilterPillItem[]>([
		{ id: 'overview', label: $i18n.t('progression.tab.overview') },
		{ id: 'activity', label: $i18n.t('progression.tab.activity') },
		{ id: 'objectives', label: $i18n.t('progression.tab.objectives') },
		{ id: 'journal', label: $i18n.t('progression.tab.journal') },
		{ id: 'compare', label: $i18n.t('progression.tab.compare') }
	]);

	let todayLabel = $derived(formatMediumDate(Math.floor(Date.now() / 1000), $i18n.locale));

	function handleTabChange(id: string) {
		const parsed = parseTab(id);
		if (parsed) {
			void loadTab(parsed);
			userTab = parsed;
		}
	}

	function handleTabHover(id: string) {
		const parsed = parseTab(id);
		if (parsed) {
			void loadTab(parsed);
		}
	}
</script>

<main class="progression-page">
	<div class="progression-inner">
		<header class="progression-header">
			<div class="header-top">
				<h1>{$i18n.t('progression.title')}</h1>
				<span class="header-date tabular-nums">{todayLabel}</span>
			</div>
			<div class="header-tabs">
				<FilterPills
					items={tabItems}
					activeId={activeTab}
					onchange={handleTabChange}
					onhover={handleTabHover}
					ariaLabel={$i18n.t('progression.title')}
				/>
			</div>
		</header>

		<div class="progression-body" role="tabpanel">
			{#key activeTab}
				<div class="tab-panel">
					{#if ActiveComp}
						<ActiveComp />
					{/if}
				</div>
			{/key}
		</div>
	</div>
</main>

<style>
	.progression-page {
		width: 100%;
		min-height: 100%;
		background: var(--bg-base);
		color: var(--text-primary);
	}

	.progression-inner {
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: var(--topbar-clearance) var(--page-gutter) 56px;
		display: flex;
		flex-direction: column;
		gap: 24px;
		min-width: 0;
	}

	.progression-header {
		display: flex;
		flex-direction: column;
		gap: 16px;
		min-width: 0;
	}

	.header-top {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
	}

	.progression-header h1 {
		font-size: 32px;
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--text-primary);
		margin: 0;
	}

	.header-date {
		font-size: 12.5px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.header-tabs {
		display: flex;
		align-items: center;
		min-width: 0;
	}

	.progression-body {
		display: flex;
		flex-direction: column;
		gap: 20px;
		min-width: 0;
	}

	.tab-panel {
		display: flex;
		flex-direction: column;
		gap: 20px;
		min-width: 0;
		animation: tabIn 70ms var(--ease-out);
	}

	@keyframes tabIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.tab-panel {
			animation: none;
		}
	}
</style>
