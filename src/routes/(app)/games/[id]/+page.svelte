<script lang="ts">
	// src/routes/(app)/games/[id]/+page.svelte
	import GamePage from '$lib/GamePage.svelte';
	import { page } from '$app/state';
	import { librarySummary } from '$lib/stores/Games.js';

	let game = $derived($librarySummary.byId.get(page.params.id ?? '') ?? null);
</script>

<GamePage {game} />
