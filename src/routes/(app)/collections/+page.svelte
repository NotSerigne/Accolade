<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { gameFilters } from '$lib/stores/uiPreferences.js';

	onMount(() => {
		gameFilters.update((f) => ({
			...f,
			libraryTab: 'collections',
			status: 'all',
			favorite: 'all',
			collection: 'all'
		}));
		void goto(resolve('/(app)/games'), { replaceState: true });
	});
</script>
