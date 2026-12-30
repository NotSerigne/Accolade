<script lang="ts">
	// src/routes/(app)/+layout.svelte
	import './layout.css';
	import TopBar from '$lib/components/TopBar.svelte';
	import { applyTheme, loadSettings, readThemeCache, settings } from '$lib/stores/settings.js';
	import { commandPaletteOpen, settingsOpen, watcherActive } from '$lib/stores/ui.js';
	import {
		loadGames,
		setupAchievementsRealtimeSync,
		syncSteamMetadata
	} from '$lib/stores/Games.js';
	import { warmSecondaryCaches } from '$lib/stores/dataCache.js';
	import { refreshSteamUser } from '$lib/stores/user.js';
	import { onMount, type Component } from 'svelte';
	import { get } from 'svelte/store';
	import { listen } from '@tauri-apps/api/event';
	import { invoke } from '@tauri-apps/api/core';
	import { goto, preloadCode } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { i18n } from '$lib/stores/i18n.js';
	import { getCurrentWindow } from '@tauri-apps/api/window';

	let { children } = $props();
	let isSetupRoute = $derived(page.url.pathname.startsWith('/setup'));
	let contentSlotEl = $state<HTMLDivElement | null>(null);

	let SettingsComponent = $state<Component | null>(null);
	let settingsLoading = false;
	let CommandPaletteComponent = $state<Component | null>(null);
	let paletteLoading = false;
	let UpdateNoticeComponent = $state<Component | null>(null);
	let updateNoticeLoading = false;

	$effect(() => {
		void page.url.pathname;
		if (contentSlotEl) {
			contentSlotEl.scrollTop = 0;
		}
	});

	$effect(() => {
		if ($settingsOpen && !SettingsComponent && !settingsLoading) {
			settingsLoading = true;
			void import('$lib/Settings.svelte')
				.then((mod) => {
					SettingsComponent = mod.default;
				})
				.finally(() => {
					settingsLoading = false;
				});
		}
	});

	$effect(() => {
		if ($commandPaletteOpen && !CommandPaletteComponent && !paletteLoading) {
			paletteLoading = true;
			void import('$lib/components/CommandPalette.svelte')
				.then((mod) => {
					CommandPaletteComponent = mod.default;
				})
				.finally(() => {
					paletteLoading = false;
				});
		}
	});

	function hasEmptyApiKeys(): boolean {
		const s = get(settings);
		return !s.steamApiKey.trim() && !s.steamGridDbApiKey.trim();
	}

	async function registerAppShortcuts(screenshotStr: string, hudStr: string): Promise<void> {
		try {
			await invoke('register_shortcuts', { screenshotStr, hudStr });
		} catch {
			// Fallback if the backend does not expose the combined shortcut command
			try {
				await invoke('update_screenshot_shortcut', { shortcutStr: screenshotStr });
			} catch (err) {
				console.error('Failed to register screenshot shortcut:', err);
			}
			try {
				await invoke('update_hud_shortcut', { shortcutStr: hudStr });
			} catch (err) {
				console.error('Failed to register HUD shortcut:', err);
			}
		}
	}

	onMount(() => {
		const onGlobalKeydown = (e: KeyboardEvent) => {
			if (isSetupRoute) return;
			if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
				e.preventDefault();
				if (get(settingsOpen)) return;
				commandPaletteOpen.update((v) => !v);
			}
		};
		window.addEventListener('keydown', onGlobalKeydown);

		const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
		if (!isTauri) {
			applyTheme(get(settings));
			return () => {
				window.removeEventListener('keydown', onGlobalKeydown);
			};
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
		let unsubscribeUpdate: (() => void) | undefined;
		let syncTimer: ReturnType<typeof setTimeout> | undefined;
		let idleTimer: ReturnType<typeof setTimeout> | undefined;
		let idleCallbackId: number | undefined;
		let rafId: number | undefined;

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

		const scheduleIdleWarmup = () => {
			const runWarmup = () => {
				if (destroyed) return;
				warmSecondaryCaches();
				void preloadCode(resolve('/(app)/games'));
				void preloadCode(resolve('/stats/'));
				void preloadCode(resolve('/screenshots/'));
			};

			rafId = window.requestAnimationFrame(() => {
				if (destroyed) return;
				if (typeof window.requestIdleCallback === 'function') {
					idleCallbackId = window.requestIdleCallback(runWarmup, { timeout: 1000 });
				} else {
					idleTimer = setTimeout(runWarmup, 0);
				}
			});
		};

		const updateTimer = setTimeout(() => {
			if (destroyed) return;
			void import('$lib/stores/update.js').then((mod) => {
				if (destroyed) return;
				unsubscribeUpdate = mod.updateState.subscribe((state) => {
					if (
						state.status !== 'idle' &&
						!state.dismissed &&
						!UpdateNoticeComponent &&
						!updateNoticeLoading
					) {
						updateNoticeLoading = true;
						void import('$lib/UpdateNotice.svelte')
							.then((noticeMod) => {
								if (!destroyed) UpdateNoticeComponent = noticeMod.default;
							})
							.finally(() => {
								updateNoticeLoading = false;
							});
					}
				});
				if (get(mod.updateState).status === 'idle') {
					void mod.checkForUpdates(true);
				}
			});
		}, 5000);

		void (async () => {
			const cachedBoot = readThemeCache();
			const cachedLooksConfigured = Boolean(cachedBoot?.setupCompleted && cachedBoot?.hasApiKeys);

			// Kick off independent IPC reads in parallel from t=0ms
			const gamesPromise = loadGames();
			const settingsPromise = loadSettings();
			const launchedMinPromise = invoke<boolean>('is_launched_minimized').catch(() => false);
			let userStarted = false;
			if (cachedLooksConfigured && !isSetupRoute) {
				userStarted = true;
				void refreshSteamUser();
			}

			await settingsPromise;
			if (destroyed) return;

			const s = get(settings);
			// Fire-and-forget combined shortcut registration so library render never waits
			void registerAppShortcuts(s.screenshotShortcut || 'F12', s.hudShortcut || 'Alt+A');

			const launchedMinimized = await launchedMinPromise;
			if (destroyed) return;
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

			scheduleIdleWarmup();

			if (!userStarted) {
				void refreshSteamUser();
			}

			await gamesPromise;
			if (destroyed) return;

			syncTimer = setTimeout(() => {
				if (destroyed) return;
				void syncSteamMetadata(s.steamApiKey, s.steamGridDbApiKey);
			}, 150);
		})();

		return () => {
			destroyed = true;
			window.removeEventListener('keydown', onGlobalKeydown);
			mediaQuery.removeEventListener('change', onThemeMediaChange);
			void unlisten.then((u) => u());
			unlistenClose?.();
			unsubscribeUpdate?.();
			clearTimeout(updateTimer);
			if (syncTimer !== undefined) clearTimeout(syncTimer);
			if (idleTimer !== undefined) clearTimeout(idleTimer);
			if (rafId !== undefined) window.cancelAnimationFrame(rafId);
			if (idleCallbackId !== undefined && typeof window.cancelIdleCallback === 'function') {
				window.cancelIdleCallback(idleCallbackId);
			}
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
		{#if CommandPaletteComponent}
			<CommandPaletteComponent />
		{/if}
	{/if}
	<div class="content-slot" bind:this={contentSlotEl}>
		<div class="route-transition">
			{@render children()}
		</div>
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
			{#if SettingsComponent}
				<SettingsComponent />
			{/if}
		</div>
	</div>
{/if}

{#if UpdateNoticeComponent}
	<UpdateNoticeComponent />
{/if}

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
		.settings-overlay,
		.settings-modal {
			animation: none;
		}
	}
</style>
