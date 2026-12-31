<script lang="ts">
	// src/routes/overlay/+layout.svelte
	import '../../lib/styles/tokens.css';

	let { children } = $props();
</script>

{@render children()}

<style>
	:global(*),
	:global(*::before),
	:global(*::after) {
		box-sizing: border-box;
	}

	:global(html),
	:global(body) {
		margin: 0;
		padding: 0;
		background: transparent !important;
		color: var(--text-primary);
		font-family:
			'Inter',
			-apple-system,
			BlinkMacSystemFont,
			'SF Pro Display',
			'SF Pro Text',
			'Segoe UI',
			system-ui,
			sans-serif;
		-webkit-font-smoothing: antialiased;
		-moz-osx-font-smoothing: grayscale;
		font-feature-settings: 'cv02', 'cv03', 'cv04', 'cv11';
		width: 100%;
		height: 100%;
		overflow: hidden !important;
	}

	@media (prefers-reduced-motion: reduce) {
		:global(*),
		:global(*::before),
		:global(*::after) {
			animation-duration: 0.01ms !important;
			animation-iteration-count: 1 !important;
			transition-duration: 0.01ms !important;
			scroll-behavior: auto !important;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		:global(:root) {
			--bg-floating: #121212;
			--bg-sidebar: #121212;
			--glass-bg: #121212;
		}

		:global(:root[data-theme='light']) {
			--bg-floating: #ffffff;
			--bg-sidebar: #ffffff;
			--glass-bg: #ffffff;
		}

		:global(*),
		:global(*::before),
		:global(*::after) {
			backdrop-filter: none !important;
			-webkit-backdrop-filter: none !important;
		}
	}
</style>
