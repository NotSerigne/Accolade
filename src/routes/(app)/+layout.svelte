<script lang="ts">
	// src/routes/(app)/+layout.svelte
	import './layout.css';
	import Settings from '$lib/Settings.svelte';
	import TopBar from '$lib/components/TopBar.svelte';
	import CommandPalette from '$lib/components/CommandPalette.svelte';
	import UpdateNotice from '$lib/UpdateNotice.svelte';
	import { applyTheme, loadSettings, settings } from '$lib/stores/settings.js';
	import { settingsOpen, watcherActive } from '$lib/stores/ui.js';
	import {
		loadGames,
		setupAchievementsRealtimeSync,
		syncSteamMetadata
	} from '$lib/stores/Games.js';
	import { refreshSteamUser } from '$lib/stores/user.js';
	import { onMount } from 'svelte';
	import { get } from 'svelte/store';
	import { listen } from '@tauri-apps/api/event';
	import { invoke } from '@tauri-apps/api/core';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { i18n } from '$lib/stores/i18n.js';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { checkForUpdates } from '$lib/stores/update.js';

	let { children } = $props();
	let isSetupRoute = $derived(page.url.pathname.startsWith('/setup'));
	let contentSlotEl = $state<HTMLDivElement | null>(null);

	$effect(() => {
		void page.url.pathname;
		if (contentSlotEl) {
			contentSlotEl.scrollTop = 0;
		}
	});

	function hasEmptyApiKeys(): boolean {
		const s = get(settings);
		return !s.steamApiKey.trim() && !s.steamGridDbApiKey.trim();
	}

	onMount(() => {
		const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
		if (!isTauri) {
			applyTheme(get(settings));
			return;
		}

		setupAchievementsRealtimeSync();

		const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
		const onThemeMediaChange = () => {
			if (get(settings).theme === 'system') {
				applyTheme(get(settings));
			}
		};
		mediaQuery.addEventListener('change', onThemeMediaChange);

		const unlisten = listen<boolean>('watcher-status', (event) => {
			watcherActive.set(event.payload);
		});

		let destroyed = false;
		let unlistenClose: (() => void) | undefined;

		const appWindow = getCurrentWindow();
		appWindow
			.onCloseRequested(async (event) => {
				const s = get(settings);
				event.preventDefault();
				if (s.minimizeToTray) {
					await invoke('hide_app');
				} else {
					await invoke('exit_app');
				}
			})
			.then((unlistenCloseFn) => {
				if (destroyed) {
					unlistenCloseFn();
					return;
				}
				unlistenClose = unlistenCloseFn;
			});

		void (async () => {
			await loadSettings();
			const s = get(settings);

			try {
				await invoke('update_screenshot_shortcut', {
					shortcutStr: s.screenshotShortcut || 'F12'
				});
			} catch (err) {
				console.error('Failed to register screenshot shortcut:', err);
			}

			try {
				await invoke('update_hud_shortcut', {
					shortcutStr: s.hudShortcut || 'Alt+A'
				});
			} catch (err) {
				console.error('Failed to register HUD shortcut:', err);
			}

			const launchedMinimized = await invoke<boolean>('is_launched_minimized');
			if (launchedMinimized && s.startMinimized) {
				await invoke('hide_app');
			}

			const needsSetup = !s.setupCompleted || hasEmptyApiKeys();

			if (needsSetup && !isSetupRoute) {
				await goto(resolve('/setup/'));
				return;
			}

			if (!needsSetup && isSetupRoute) {
				await goto(resolve('/'));
				return;
			}

			await loadGames();
			void refreshSteamUser();
			void syncSteamMetadata(s.steamApiKey, s.steamGridDbApiKey);
			void checkForUpdates(true);
		})();

		return () => {
			destroyed = true;
			mediaQuery.removeEventListener('change', onThemeMediaChange);
			void unlisten.then((u) => u());
			unlistenClose?.();
		};
	});

	function closeSettings(): void {
		settingsOpen.set(false);
	}
</script>

<svelte:head>
	<link rel="icon" href="/favicon.svg" />
</svelte:head>

<div class="app-shell">
	{#if !isSetupRoute}
		<TopBar />
		<CommandPalette />
	{/if}
	<div class="content-slot" bind:this={contentSlotEl}>
		{#key page.url.pathname}
			<div class="route-transition">
				{@render children()}
			</div>
		{/key}
	</div>
</div>

{#if $settingsOpen}
	<div class="settings-overlay">
		<button
			type="button"
			class="settings-backdrop"
			aria-label={$i18n.t('button.close')}
			onclick={closeSettings}
		></button>
		<div class="settings-modal" role="dialog" aria-modal="true" aria-labelledby="settings-title">
			<Settings />
		</div>
	</div>
{/if}

<UpdateNotice />

<style>
	.app-shell {
		position: relative;
		width: 100vw;
		height: 100vh;
		overflow: hidden;
		background: var(--bg-base);
		color: var(--text-primary);
	}

	.content-slot {
		width: 100%;
		height: 100%;
		overflow-y: auto;
		overflow-x: hidden;
		display: flex;
		flex-direction: column;
		scrollbar-width: none;
		-ms-overflow-style: none;
	}

	.content-slot::-webkit-scrollbar {
		display: none;
		width: 0;
		height: 0;
	}

	.route-transition {
		width: 100%;
		display: flex;
		flex-direction: column;
		flex: 1 0 auto;
		min-width: 0;
		animation: route-enter var(--dur-med) var(--ease-out) backwards;
	}

	.settings-overlay {
		position: fixed;
		inset: 0;
		background: rgba(0, 0, 0, 0.68);
		backdrop-filter: blur(14px);
		-webkit-backdrop-filter: blur(14px);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		z-index: 1000;
		animation: settings-fade-in 0.2s var(--ease-out) backwards;
	}

	.settings-backdrop {
		position: absolute;
		inset: 0;
		border: 0;
		padding: 0;
		margin: 0;
		background: transparent;
		cursor: default;
	}

	.settings-modal {
		position: relative;
		width: min(960px, 100%);
		height: min(86vh, 800px);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-xl);
		overflow: hidden;
		box-shadow: var(--shadow-modal);
		z-index: 1;
		animation: settings-spring-in 0.28s var(--ease-spring) backwards;
	}

	:global([data-theme='light']) .settings-modal {
		border-color: var(--border-hover);
	}

	@keyframes route-enter {
		from {
			opacity: 0;
			transform: translateY(10px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@keyframes settings-fade-in {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes settings-spring-in {
		from {
			opacity: 0;
			transform: scale(0.97) translateY(8px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.route-transition,
		.settings-overlay,
		.settings-modal {
			animation: none;
		}
	}
</style>
