<script lang="ts">
	// src/routes/(app)/games/[id]/+page.svelte
	import GamePage from '$lib/GamePage.svelte';
	import { page } from '$app/state';
	import { games } from '$lib/stores/Games.js';

	let game = $derived($games.find((g) => g.id === page.params.id) ?? null);
</script>

<GamePage {game} />
