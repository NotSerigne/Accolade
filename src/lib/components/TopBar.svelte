<script lang="ts">
	// src/lib/components/TopBar.svelte
	import { onMount } from 'svelte';
	import { goto, preloadCode } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { invoke } from '@tauri-apps/api/core';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { get } from 'svelte/store';
	import {
		profileRank,
		syncSteamMetadata,
		totalCompletedGames,
		totalUnlockedAchievements
	} from '$lib/stores/Games.js';
	import { settings } from '$lib/stores/settings.js';
	import { steamUser } from '$lib/stores/user.js';
	import { selectedGameId } from '$lib/stores/selectedGame.js';
	import { runningGame } from '$lib/stores/runningGame.js';
	import { commandPaletteOpen, isSyncing, settingsOpen, watcherActive } from '$lib/stores/ui.js';
	import { reopenUpdateNotice, updateState } from '$lib/stores/update.js';
	import { i18n } from '$lib/stores/i18n.js';
	import { getUserInitials } from '$lib/stores/customArtwork.js';

	let profileOpen = $state(false);
	let avatarWrapEl = $state<HTMLDivElement | null>(null);
	let isMaximized = $state(false);

	let showUpdatePill = $derived($updateState.status === 'available' && $updateState.dismissed);
	let updateVersionTag = $derived(
		$updateState.version
			? $updateState.version.startsWith('v')
				? $updateState.version
				: `v${$updateState.version}`
			: ''
	);

	let pathname = $derived(String(page.url.pathname));
	let isHome = $derived(pathname === '/' || pathname === '');
	let isLibrary = $derived(
		pathname.startsWith('/games') ||
			pathname.startsWith('/favorites') ||
			pathname.startsWith('/collections')
	);
	let isProgression = $derived(
		pathname.startsWith('/stats') ||
			pathname.startsWith('/objectives') ||
			pathname.startsWith('/journal') ||
			pathname.startsWith('/compare')
	);
	let isCaptures = $derived(pathname.startsWith('/screenshots'));

	let displayName = $derived(
		$steamUser?.personaname || $settings.raUsername || $i18n.t('settings.unknownPlayer')
	);
	let avatarInitials = $derived(
		getUserInitials(
			$steamUser?.personaname || $settings.raUsername || $i18n.t('settings.unknownPlayer')
		)
	);
	let avatarLoadError = $state(false);

	$effect(() => {
		void $steamUser?.avatarfull;
		avatarLoadError = false;
	});

	function preloadNav(target: 'home' | 'library' | 'progression' | 'captures') {
		if (target === 'home') {
			void preloadCode(resolve('/'));
		} else if (target === 'library') {
			void preloadCode(resolve('/(app)/games'));
		} else if (target === 'progression') {
			void preloadCode(resolve('/stats/'));
		} else {
			void preloadCode(resolve('/screenshots/'));
		}
	}

	function navigate(target: 'home' | 'library' | 'progression' | 'captures') {
		profileOpen = false;
		settingsOpen.set(false);
		if (target === 'home') {
			selectedGameId.set(null);
			void goto(resolve('/'));
		} else if (target === 'library') {
			selectedGameId.set(null);
			void goto(resolve('/(app)/games'));
		} else if (target === 'progression') {
			void goto(resolve('/stats/'));
		} else {
			void goto(resolve('/screenshots/'));
		}
	}

	async function handleSync() {
		if ($isSyncing) return;
		await syncSteamMetadata();
	}

	function openSettings() {
		profileOpen = false;
		settingsOpen.set(true);
	}

	function openRunningGame() {
		const gid = $runningGame?.game_id;
		if (!gid) return;
		profileOpen = false;
		selectedGameId.set(gid);
		void goto(resolve('/(app)/games/[id]', { id: gid }));
	}

	async function winMinimize() {
		try {
			await getCurrentWindow().minimize();
		} catch {
			// Ignore outside Tauri runtime
		}
	}

	async function winToggleMaximize() {
		try {
			const win = getCurrentWindow();
			await win.toggleMaximize();
			isMaximized = await win.isMaximized();
		} catch {
			// Ignore outside Tauri runtime
		}
	}

	async function winClose() {
		try {
			const s = get(settings);
			if (s.minimizeToTray) {
				await invoke('hide_app');
			} else {
				await invoke('exit_app');
			}
		} catch {
			try {
				await getCurrentWindow().close();
			} catch {
				// Ignore outside Tauri runtime
			}
		}
	}

	async function handleDragMouseDown(e: MouseEvent) {
		if (e.buttons !== 1) return;
		try {
			await getCurrentWindow().startDragging();
		} catch {
			// Ignore outside Tauri runtime
		}
	}

	onMount(() => {
		const onDocPointer = (e: MouseEvent) => {
			const target = e.target as Node;
			if (profileOpen && avatarWrapEl && !avatarWrapEl.contains(target)) {
				profileOpen = false;
			}
		};
		const onKey = (e: KeyboardEvent) => {
			if (e.key === 'Escape' && profileOpen) profileOpen = false;
		};

		window.addEventListener('mousedown', onDocPointer);
		window.addEventListener('keydown', onKey);
		return () => {
			window.removeEventListener('mousedown', onDocPointer);
			window.removeEventListener('keydown', onKey);
		};
	});
</script>

<header class="floating-topbar">
	<!-- Left: Floating 4-tab navigation pill (zero logo, zero sidebar) -->
	<nav class="nav-pill" aria-label="Navigation">
		<button
			type="button"
			class="nav-tab"
			class:active={isHome}
			aria-current={isHome ? 'page' : undefined}
			onpointerenter={() => preloadNav('home')}
			onfocus={() => preloadNav('home')}
			onclick={() => navigate('home')}
		>
			{$i18n.t('sidebar.home')}
		</button>
		<button
			type="button"
			class="nav-tab"
			class:active={isLibrary}
			aria-current={isLibrary ? 'page' : undefined}
			onpointerenter={() => preloadNav('library')}
			onfocus={() => preloadNav('library')}
			onclick={() => navigate('library')}
		>
			{$i18n.t('topbar.library')}
		</button>
		<button
			type="button"
			class="nav-tab"
			class:active={isProgression}
			aria-current={isProgression ? 'page' : undefined}
			onpointerenter={() => preloadNav('progression')}
			onfocus={() => preloadNav('progression')}
			onclick={() => navigate('progression')}
		>
			{$i18n.t('nav.progression')}
		</button>
		<button
			type="button"
			class="nav-tab"
			class:active={isCaptures}
			aria-current={isCaptures ? 'page' : undefined}
			onpointerenter={() => preloadNav('captures')}
			onfocus={() => preloadNav('captures')}
			onclick={() => navigate('captures')}
		>
			{$i18n.t('nav.captures')}
		</button>
	</nav>

	<!-- Central draggable spacer -->
	<!-- svelte-ignore a11y_no_static_element_interactions -->
	<div
		class="drag-spacer"
		data-tauri-drag-region
		onmousedown={handleDragMouseDown}
		ondblclick={() => void winToggleMaximize()}
	></div>

	<!-- Right: icon-only dark circular buttons + window controls pill -->
	<div class="right-controls">
		{#if showUpdatePill}
			<button
				type="button"
				class="update-pill"
				aria-label={$i18n.t('update.available', { version: $updateState.version ?? '' })}
				title={$i18n.t('update.available', { version: $updateState.version ?? '' })}
				onclick={() => {
					profileOpen = false;
					reopenUpdateNotice();
				}}
			>
				<span class="update-pill-dot" aria-hidden="true"></span>
				<svg
					width="14"
					height="14"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2.1"
					stroke-linecap="round"
					stroke-linejoin="round"
					aria-hidden="true"
				>
					<path d="M12 3v12" />
					<polyline points="7 10 12 15 17 10" />
					<path d="M5 20h14" />
				</svg>
				{#if updateVersionTag}
					<span class="update-pill-version tabular-nums">{updateVersionTag}</span>
				{/if}
			</button>
		{/if}

		<button
			type="button"
			class="circle-btn"
			aria-label={$i18n.t('command.title')}
			title={`${$i18n.t('command.title')} (Ctrl+K)`}
			onclick={() => commandPaletteOpen.set(true)}
		>
			<svg
				width="16"
				height="16"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2"
				stroke-linecap="round"
				aria-hidden="true"
			>
				<circle cx="11" cy="11" r="7" />
				<line x1="20" y1="20" x2="16.2" y2="16.2" />
			</svg>
		</button>

		<button
			type="button"
			class="circle-btn"
			class:is-syncing={$isSyncing}
			aria-label={$i18n.t('topbar.sync')}
			title={`${$i18n.t('topbar.syncTitle')} · ${
				$watcherActive ? $i18n.t('sidebar.watcher.active') : $i18n.t('sidebar.watcher.inactive')
			}`}
			disabled={$isSyncing}
			onclick={() => void handleSync()}
		>
			<svg
				class="sync-icon"
				width="16"
				height="16"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"
			>
				<path d="M21 2v6h-6" />
				<path d="M3 12a9 9 0 0 1 15-6.7L21 8" />
				<path d="M3 22v-6h6" />
				<path d="M21 12a9 9 0 0 1-15 6.7L3 16" />
			</svg>
			<span class="watcher-pip" class:active={$watcherActive} aria-hidden="true"></span>
		</button>

		<div class="avatar-wrap" bind:this={avatarWrapEl}>
			<button
				type="button"
				class="avatar-btn"
				class:open={profileOpen}
				aria-haspopup="true"
				aria-expanded={profileOpen}
				aria-label={displayName}
				title={`${displayName} · LVL ${$profileRank.level} (${$profileRank.progressPct}%)`}
				onclick={() => (profileOpen = !profileOpen)}
			>
				<svg class="avatar-ring" viewBox="0 0 40 40" width="40" height="40" aria-hidden="true">
					<circle class="avatar-ring-track" cx="20" cy="20" r="18.5" fill="none" />
					<circle
						class="avatar-ring-progress"
						class:is-empty={$profileRank.progressPct <= 0}
						cx="20"
						cy="20"
						r="18.5"
						fill="none"
						stroke-dasharray="116.24"
						stroke-dashoffset={116.24 *
							(1 - Math.max(0, Math.min(100, $profileRank.progressPct)) / 100)}
					/>
				</svg>
				<span class="avatar-media">
					{#if $steamUser?.avatarfull && !avatarLoadError}
						<img
							src={$steamUser.avatarfull}
							alt={displayName}
							onerror={() => (avatarLoadError = true)}
						/>
					{:else}
						<span class="avatar-initials">{avatarInitials}</span>
					{/if}
				</span>
				<span class="avatar-level-pill" aria-hidden="true">{$profileRank.level}</span>
			</button>

			{#if profileOpen}
				<div class="profile-popover" role="region" aria-label={displayName}>
					<div class="popover-head">
						<div class="popover-avatar">
							{#if $steamUser?.avatarfull && !avatarLoadError}
								<img
									src={$steamUser.avatarfull}
									alt={displayName}
									onerror={() => (avatarLoadError = true)}
								/>
							{:else}
								<span>{avatarInitials}</span>
							{/if}
						</div>
						<div class="popover-identity">
							<div class="popover-name-row">
								<span class="popover-name">{displayName}</span>
								<span class="lvl-pill tabular-nums">LVL {$profileRank.level}</span>
							</div>
							<div class="xp-track">
								<div class="xp-fill" style:width="{$profileRank.progressPct}%"></div>
							</div>
							<div class="xp-meta tabular-nums">
								<span>
									{$profileRank.currentLevelXp.toLocaleString($i18n.locale)} / {$profileRank.nextLevelXp.toLocaleString(
										$i18n.locale
									)} XP
								</span>
								<span>{$profileRank.progressPct}%</span>
							</div>
						</div>
					</div>

					<div class="popover-stats">
						<div class="p-stat">
							<span class="p-stat-val tabular-nums">{$totalUnlockedAchievements}</span>
							<span class="p-stat-lbl">{$i18n.t('progression.byAchievements')}</span>
						</div>
						<div class="p-stat">
							<span class="p-stat-val is-gold tabular-nums">{$totalCompletedGames}</span>
							<span class="p-stat-lbl">{$i18n.t('main.platinums')}</span>
						</div>
						<div class="p-stat">
							<span class="p-stat-val tabular-nums"
								>{$profileRank.score.toLocaleString($i18n.locale)} G</span
							>
							<span class="p-stat-lbl">{$i18n.t('main.gamerscore')}</span>
						</div>
					</div>

					{#if $runningGame}
						<button
							type="button"
							class="popover-running"
							onclick={openRunningGame}
							disabled={!$runningGame.game_id}
						>
							<span class="running-dot" aria-hidden="true"></span>
							<span class="running-name">{$runningGame.name}</span>
						</button>
					{/if}

					<div class="popover-footer">
						<div class="watcher-row">
							<span class="watcher-dot" class:active={$watcherActive} aria-hidden="true"></span>
							<span>
								{$watcherActive
									? $i18n.t('sidebar.watcher.active')
									: $i18n.t('sidebar.watcher.inactive')}
							</span>
						</div>
						<button type="button" class="settings-cta" onclick={openSettings}>
							<svg
								width="14"
								height="14"
								viewBox="0 0 24 24"
								fill="none"
								stroke="currentColor"
								stroke-width="2"
								aria-hidden="true"
							>
								<circle cx="12" cy="12" r="3" />
								<path
									d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01A1.65 1.65 0 0 0 9.9 3.1V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"
								/>
							</svg>
							<span>{$i18n.t('nav.settings')}</span>
						</button>
					</div>
				</div>
			{/if}
		</div>

		<div class="window-controls" role="group" aria-label="Window controls">
			<button
				type="button"
				class="win-btn"
				aria-label={$i18n.t('window.minimize')}
				onclick={() => void winMinimize()}
			>
				<svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true">
					<line x1="2" y1="6" x2="10" y2="6" stroke="currentColor" stroke-width="1.4" />
				</svg>
			</button>
			<button
				type="button"
				class="win-btn"
				aria-label={$i18n.t('window.maximize')}
				onclick={() => void winToggleMaximize()}
			>
				{#if isMaximized}
					<svg width="10" height="10" viewBox="0 0 12 12" fill="none" aria-hidden="true">
						<rect x="2" y="4" width="6" height="6" stroke="currentColor" stroke-width="1.2" />
						<path d="M4 4V2h6v6H8" stroke="currentColor" stroke-width="1.2" />
					</svg>
				{:else}
					<svg width="10" height="10" viewBox="0 0 12 12" fill="none" aria-hidden="true">
						<rect x="2" y="2" width="8" height="8" stroke="currentColor" stroke-width="1.3" />
					</svg>
				{/if}
			</button>
			<button
				type="button"
				class="win-btn is-close"
				aria-label={$i18n.t('window.close')}
				onclick={() => void winClose()}
			>
				<svg width="11" height="11" viewBox="0 0 12 12" aria-hidden="true">
					<line x1="2.5" y1="2.5" x2="9.5" y2="9.5" stroke="currentColor" stroke-width="1.4" />
					<line x1="9.5" y1="2.5" x2="2.5" y2="9.5" stroke="currentColor" stroke-width="1.4" />
				</svg>
			</button>
		</div>
	</div>
</header>

<style>
	.floating-topbar {
		position: fixed;
		top: 14px;
		left: var(--page-gutter);
		right: var(--page-gutter);
		z-index: 200;
		display: flex;
		align-items: center;
		gap: 12px;
		overflow: visible;
		pointer-events: none;
	}

	.nav-pill,
	.right-controls {
		pointer-events: auto;
	}

	.drag-spacer {
		flex: 1;
		height: 38px;
		pointer-events: auto;
		-webkit-app-region: drag;
	}

	.nav-pill {
		display: inline-flex;
		align-items: center;
		gap: 3px;
		height: 40px;
		padding: 3px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating);
		border: 1px solid var(--border-subtle);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow: var(--shadow-floating);
	}

	.nav-tab {
		height: 32px;
		padding: 0 15px;
		border-radius: var(--radius-pill);
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 13px;
		font-weight: 500;
		line-height: 1;
		white-space: nowrap;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.nav-tab:hover:not(.active) {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.nav-tab.active {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
		box-shadow: 0 2px 10px var(--accent-glow);
	}

	.right-controls {
		display: flex;
		align-items: center;
		gap: 8px;
		overflow: visible;
		flex-shrink: 0;
	}

	.circle-btn {
		position: relative;
		width: 40px;
		height: 40px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow: var(--shadow-floating);
		color: var(--text-secondary);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.circle-btn:hover:not(:disabled) {
		color: var(--text-primary);
		border-color: var(--border-hover);
		background: var(--bg-surface-elevated);
	}

	.circle-btn:hover:not(:disabled) {
		transform: translateY(-1px);
	}

	.sync-icon {
		transition: transform var(--dur-med) var(--ease-out);
	}

	.circle-btn:hover:not(:disabled):not(.is-syncing) .sync-icon {
		transform: rotate(35deg);
	}

	.circle-btn.is-syncing .sync-icon {
		animation: spin 1.1s linear infinite;
	}

	.circle-btn:disabled {
		cursor: wait;
	}

	@keyframes spin {
		from {
			transform: rotate(0deg);
		}
		to {
			transform: rotate(360deg);
		}
	}

	.watcher-pip {
		position: absolute;
		top: 0;
		right: 0;
		z-index: 2;
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--status-err);
		box-shadow: 0 0 0 2px var(--bg-floating-solid);
		pointer-events: none;
	}

	:global([data-theme='light']) .watcher-pip {
		box-shadow: 0 0 0 2px var(--bg-surface);
	}

	.watcher-pip.active {
		background: var(--status-ok);
	}

	.watcher-pip.active::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: 50%;
		background: var(--status-ok);
		opacity: 0;
		transform: scale(1);
		pointer-events: none;
		animation: pip-pulse 2.2s var(--ease-out) infinite;
	}

	@keyframes pip-pulse {
		0% {
			opacity: 0.55;
			transform: scale(1);
		}
		70%,
		100% {
			opacity: 0;
			transform: scale(2.4);
		}
	}

	.avatar-wrap {
		position: relative;
		flex-shrink: 0;
		overflow: visible;
	}

	.avatar-btn {
		position: relative;
		width: 40px;
		height: 40px;
		border-radius: 50%;
		overflow: visible;
		padding: 0;
		border: none;
		background: transparent;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		cursor: pointer;
		color: var(--text-primary);
		transition: transform var(--dur-fast) var(--ease-out);
	}

	.avatar-btn:hover {
		transform: translateY(-1px);
	}

	.avatar-btn:focus-visible {
		outline: none;
		box-shadow:
			0 0 0 2px var(--bg-base),
			0 0 0 4px var(--accent);
	}

	.avatar-ring {
		position: absolute;
		inset: 0;
		width: 100%;
		height: 100%;
		transform: rotate(-90deg);
		pointer-events: none;
		z-index: 1;
	}

	.avatar-ring-track {
		stroke: var(--border-hover);
		stroke-width: 2.2;
	}

	.avatar-ring-progress {
		stroke: var(--accent);
		stroke-width: 2.2;
		stroke-linecap: round;
		transition:
			stroke-dashoffset var(--dur-slow) var(--ease-out),
			opacity var(--dur-fast) var(--ease-out);
	}

	.avatar-ring-progress.is-empty {
		opacity: 0;
	}

	.avatar-media {
		position: relative;
		z-index: 1;
		width: 32px;
		height: 32px;
		border-radius: 50%;
		overflow: hidden;
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		justify-content: center;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.avatar-media img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.avatar-initials {
		font-size: 11px;
		font-weight: 700;
		line-height: 1;
		color: var(--text-primary);
		letter-spacing: 0.02em;
	}

	.avatar-level-pill {
		position: absolute;
		left: 50%;
		bottom: -5px;
		transform: translateX(-50%);
		z-index: 2;
		min-width: 18px;
		height: 15px;
		padding: 0 5px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-hover);
		color: var(--text-primary);
		font-size: 9.5px;
		font-weight: 700;
		line-height: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-variant-numeric: tabular-nums;
		box-shadow: 0 2px 6px rgba(0, 0, 0, 0.48);
		pointer-events: none;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	:global([data-theme='light']) .avatar-level-pill {
		background: var(--bg-surface);
		box-shadow: 0 2px 6px rgba(0, 0, 0, 0.14);
	}

	.avatar-btn:hover .avatar-media,
	.avatar-btn.open .avatar-media {
		border-color: var(--border-hover);
	}

	.avatar-btn:hover .avatar-level-pill,
	.avatar-btn.open .avatar-level-pill {
		border-color: var(--accent-border);
	}

	.profile-popover {
		position: absolute;
		top: calc(100% + 10px);
		right: 0;
		width: min(300px, calc(100vw - 24px));
		max-height: calc(100vh - 80px);
		overflow-y: auto;
		background: var(--bg-surface);
		border: 1px solid var(--border-hover);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-modal);
		padding: 16px;
		display: flex;
		flex-direction: column;
		gap: 14px;
		z-index: 250;
		transform-origin: top right;
		animation: popover-in 200ms var(--ease-spring) backwards;
	}

	@keyframes popover-in {
		from {
			opacity: 0;
			transform: scale(0.96) translateY(-8px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}

	.popover-head {
		display: flex;
		align-items: center;
		gap: 12px;
	}

	.popover-avatar {
		width: 44px;
		height: 44px;
		border-radius: 50%;
		overflow: hidden;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 14px;
		font-weight: 700;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.popover-avatar img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.popover-identity {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.popover-name-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
	}

	.popover-name {
		font-size: 14px;
		font-weight: 700;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.lvl-pill {
		font-size: 10px;
		font-weight: 700;
		padding: 2px 7px;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
		color: var(--active-text);
		flex-shrink: 0;
	}

	.xp-track {
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.xp-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow) var(--ease-out);
	}

	.xp-meta {
		display: flex;
		justify-content: space-between;
		font-size: 10.5px;
		color: var(--text-muted);
	}

	.popover-stats {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: 8px;
		padding: 12px 0;
		border-top: 1px solid var(--border-subtle);
		border-bottom: 1px solid var(--border-subtle);
	}

	.p-stat {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.p-stat-val {
		font-size: 14px;
		font-weight: 700;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.p-stat-val.is-gold {
		color: var(--gold-bright);
	}

	:global([data-theme='light']) .p-stat-val.is-gold {
		color: var(--gold);
	}

	.p-stat-lbl {
		font-size: 10.5px;
		color: var(--text-muted);
	}

	.popover-running {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 8px 10px;
		border-radius: 10px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-primary);
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out);
	}

	.popover-running:hover:not(:disabled) {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	.running-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--status-ok);
		flex-shrink: 0;
	}

	.running-name {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.popover-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
	}

	.watcher-row {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		font-size: 12px;
		color: var(--text-secondary);
	}

	.watcher-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--status-err);
		flex-shrink: 0;
	}

	.watcher-dot.active {
		background: var(--status-ok);
	}

	.settings-cta {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		height: 32px;
		padding: 0 13px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.settings-cta:hover {
		opacity: 0.9;
		transform: translateY(-1px);
	}

	.window-controls {
		display: inline-flex;
		align-items: center;
		gap: 2px;
		height: 40px;
		padding: 0 5px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating);
		border: 1px solid var(--border-subtle);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow: var(--shadow-floating);
		flex-shrink: 0;
	}

	.win-btn {
		width: 28px;
		height: 28px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out);
	}

	.win-btn:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.win-btn.is-close:hover {
		background: color-mix(in srgb, var(--status-err) 16%, transparent);
		color: var(--status-err);
	}

	.update-pill {
		position: relative;
		height: 40px;
		padding: 0 13px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--accent-border);
		background: var(--bg-floating);
		backdrop-filter: blur(18px);
		-webkit-backdrop-filter: blur(18px);
		box-shadow: var(--shadow-floating);
		color: var(--text-primary);
		font-size: 12px;
		font-weight: 600;
		line-height: 1;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		flex-shrink: 0;
		cursor: pointer;
		white-space: nowrap;
		animation: update-pill-in var(--dur-slow) var(--ease-spring) both;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	@keyframes update-pill-in {
		from {
			opacity: 0;
			transform: scale(0.92);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.update-pill:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--accent);
		transform: translateY(-1px);
	}

	.update-pill-dot {
		position: relative;
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--accent);
		flex-shrink: 0;
	}

	.update-pill-dot::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: 50%;
		background: var(--accent);
		opacity: 0;
		transform: scale(1);
		pointer-events: none;
		animation: pip-pulse 2.2s var(--ease-out) infinite;
	}

	@media (max-width: 720px) {
		.floating-topbar {
			left: 12px;
			right: 12px;
			gap: 8px;
		}
		.nav-tab {
			padding: 0 11px;
			font-size: 12px;
		}
		.update-pill {
			width: 40px;
			padding: 0;
		}
		.update-pill-dot,
		.update-pill-version {
			display: none;
		}
		.window-controls {
			display: none;
		}
	}

	@media (max-width: 560px) {
		.floating-topbar {
			gap: 6px;
		}
		.nav-pill {
			height: 36px;
			gap: 2px;
		}
		.nav-tab {
			height: 28px;
			padding: 0 9px;
			font-size: 11.5px;
		}
		.right-controls {
			gap: 6px;
		}
		.circle-btn,
		.avatar-btn,
		.update-pill {
			width: 36px;
			height: 36px;
		}
		.avatar-media {
			width: 28px;
			height: 28px;
		}
		.avatar-initials {
			font-size: 10px;
		}
		.avatar-level-pill {
			min-width: 16px;
			height: 14px;
			padding: 0 4px;
			font-size: 9px;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.watcher-pip.active::after,
		.update-pill,
		.update-pill-dot::after,
		.profile-popover,
		.circle-btn.is-syncing .sync-icon {
			animation: none;
		}

		.watcher-pip.active::after,
		.update-pill-dot::after {
			opacity: 0;
		}

		.nav-tab,
		.circle-btn,
		.update-pill,
		.avatar-btn,
		.avatar-ring-progress,
		.avatar-media,
		.avatar-level-pill,
		.sync-icon,
		.xp-fill,
		.popover-running,
		.settings-cta,
		.win-btn {
			transition: none;
		}

		.circle-btn:hover:not(:disabled),
		.update-pill:hover,
		.avatar-btn:hover,
		.circle-btn:hover:not(:disabled):not(.is-syncing) .sync-icon,
		.settings-cta:hover {
			transform: none;
		}
	}
</style>
