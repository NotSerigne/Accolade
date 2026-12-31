<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { gameFilters } from '$lib/stores/uiPreferences.js';

	onMount(() => {
		gameFilters.setTab('favorites');
		void goto(resolve('/(app)/games'), { replaceState: true });
	});
</script>
