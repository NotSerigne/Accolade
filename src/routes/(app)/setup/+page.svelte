<script lang="ts">
	import { get } from 'svelte/store';
	import { onDestroy } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { i18n, languageOptions } from '$lib/stores/i18n.js';
	import { syncSteamMetadata } from '$lib/stores/Games.js';
	import { refreshSteamUser } from '$lib/stores/user.js';
	import { applyTheme, saveSettings, settings, type AppSettings } from '$lib/stores/settings.js';
	let draft = $state<AppSettings>({ ...get(settings) });
	let isSaving = $state(false);
	let saveError = $state('');
	let saveSuccess = $state('');
	let previewAudio = $state<HTMLAudioElement | null>(null);
	let previewingSound = $state('');

	const accentPresets = [
		'#ffffff',
		'#c8a96e',
		'#4ac8ff',
		'#3ddc84',
		'#a78bfa',
		'#ff6b6b',
		'#fb923c'
	] as const;
	const soundValues = [
		'none',
		'PS4.mp3',
		'PS5.mp3',
		'PS5 Platinum.mp3',
		'Steam.mp3',
		'Steamdeck.mp3',
		'Windows 8.mp3',
		'Windows 10.mp3',
		'Windows 11.mp3',
		'Xbox.mp3',
		'Xbox Rare.mp3'
	] as const;
	const positionValues = [
		'top-left',
		'top-center',
		'top-right',
		'bottom-left',
		'bottom-center',
		'bottom-right'
	] as const;
	const positionLabelKeys = {
		'top-left': 'setup.position.top-left',
		'top-center': 'setup.position.top-center',
		'top-right': 'setup.position.top-right',
		'bottom-left': 'setup.position.bottom-left',
		'bottom-center': 'setup.position.bottom-center',
		'bottom-right': 'setup.position.bottom-right'
	} as const;
	const steamAccountUrl = 'https://store.steampowered.com/account/';
	const steamApiKeyUrl = 'https://steamcommunity.com/dev/apikey';
	const steamGridDbApiUrl = 'https://www.steamgriddb.com/profile/preferences/api';

	let soundOptions = $derived.by(() => {
		return soundValues.map((value) => ({
			value,
			label: value === 'none' ? $i18n.t('setup.sound.none') : value.replace('.mp3', '')
		}));
	});

	let positionOptions = $derived.by(() => {
		return positionValues.map((value) => ({
			value,
			label: $i18n.t(positionLabelKeys[value]),
			style:
				value === 'top-left'
					? 'grid-area: 1 / 1 / 2 / 2;'
					: value === 'top-center'
						? 'grid-area: 1 / 2 / 2 / 3;'
						: value === 'top-right'
							? 'grid-area: 1 / 3 / 2 / 4;'
							: value === 'bottom-left'
								? 'grid-area: 3 / 1 / 4 / 2;'
								: value === 'bottom-center'
									? 'grid-area: 3 / 2 / 4 / 3;'
									: 'grid-area: 3 / 3 / 4 / 4;'
		}));
	});

	$effect(() => {
		applyTheme({ ...draft });
	});

	$effect(() => {
		if (draft.language !== get(settings).language) {
			settings.update((s) => ({ ...s, language: draft.language }));
		}
	});

	onDestroy(() => {
		applyTheme({ ...get(settings) });
	});

	function previewSound(filename: string): void {
		if (previewAudio) {
			previewAudio.pause();
			previewAudio = null;
		}
		if (!filename || filename === 'none' || previewingSound === filename) {
			previewingSound = '';
			return;
		}
		const audio = new Audio(`/sounds/${encodeURIComponent(filename)}`);
		audio.volume = 0.7;
		previewAudio = audio;
		previewingSound = filename;
		audio.play().catch(() => {});
		audio.addEventListener('ended', () => {
			previewingSound = '';
			previewAudio = null;
		});
	}

	async function testNotification(): Promise<void> {
		try {
			const { Store } = await import('@tauri-apps/plugin-store');
			const store = await Store.load('settings.json');
			await store.set('windowPosition', draft.windowPosition);
			await store.set('notificationSound', draft.notificationSound);
			await store.save();

			const { invoke } = await import('@tauri-apps/api/core');
			await invoke('test_achievement_notif');
		} catch (error) {
			saveError = $i18n.t('setup.errorTest', {
				details: error instanceof Error ? error.message : String(error)
			});
		}
	}

	async function save(): Promise<void> {
		if (isSaving) return;

		isSaving = true;
		saveError = '';
		saveSuccess = '';

		try {
			const next: AppSettings = {
				...draft,
				setupCompleted: true,
				searchPaths: [...draft.searchPaths]
			};
			await saveSettings(next);
			saveSuccess = $i18n.t('setup.saved');

			// Trigger immediate sync
			void refreshSteamUser();
			void syncSteamMetadata(next.steamApiKey, next.steamGridDbApiKey);

			await goto(resolve('/'));
		} catch (error) {
			saveError = $i18n.t('setup.errorSave', {
				details: error instanceof Error ? error.message : String(error)
			});
		} finally {
			isSaving = false;
		}
	}
</script>

<main class="setup-page">
	<header class="page-header">
		<h1>{$i18n.t('setup.title')}</h1>
		<p>{$i18n.t('setup.subtitle')}</p>
	</header>

	{#if saveError}
		<div class="feedback error">{saveError}</div>
	{/if}
	{#if saveSuccess}
		<div class="feedback success">{saveSuccess}</div>
	{/if}

	<section class="section">
		<h2>{$i18n.t('setup.steam')}</h2>
		<div class="field">
			<label for="steamId">{$i18n.t('setup.steamId')}</label>
			<input
				id="steamId"
				class="control mono"
				type="text"
				bind:value={draft.steamId}
				placeholder="7656119XXXXXXXXXX"
			/>
			<a class="setup-link" href={steamAccountUrl} target="_blank" rel="noreferrer">
				{$i18n.t('setup.link.steamId')}
			</a>
		</div>
		<div class="field" style="margin-top: 12px;">
			<label for="steamApiKey">{$i18n.t('setup.steamApiKey')}</label>
			<input
				id="steamApiKey"
				class="control mono"
				type="password"
				bind:value={draft.steamApiKey}
				placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
			/>
			<a class="setup-link" href={steamApiKeyUrl} target="_blank" rel="noreferrer">
				{$i18n.t('setup.link.steamApiKey')}
			</a>
		</div>
		<div class="field" style="margin-top: 12px;">
			<label for="sgdbApiKey">{$i18n.t('setup.sgdbApiKey')}</label>
			<input
				id="sgdbApiKey"
				class="control mono"
				type="password"
				bind:value={draft.steamGridDbApiKey}
				placeholder="XXXXXXXXXXXXXXXXXXXXXXXXXXXXXXXX"
			/>
			<a class="setup-link" href={steamGridDbApiUrl} target="_blank" rel="noreferrer">
				{$i18n.t('setup.link.sgdbApiKey')}
			</a>
		</div>
	</section>

	<section class="section">
		<h2>{$i18n.t('setup.language')}</h2>
		<select class="control" bind:value={draft.language}>
			{#each languageOptions as option (option.value)}
				<option value={option.value}>{option.label}</option>
			{/each}
		</select>
	</section>

	<section class="section">
		<h2>{$i18n.t('setup.notifications')}</h2>
		<div class="row">
			<fieldset class="field">
				<legend>{$i18n.t('setup.position')}</legend>
				<div class="position-grid">
					{#each positionOptions as pos (pos.value)}
						<button
							type="button"
							class="pos-btn"
							style={pos.style}
							class:active={draft.windowPosition === pos.value}
							onclick={() => (draft.windowPosition = pos.value as AppSettings['windowPosition'])}
							aria-label={pos.label}
						>
							{pos.label}
						</button>
					{/each}
				</div>
			</fieldset>

			<fieldset class="field">
				<legend>{$i18n.t('setup.sound')}</legend>
				<div class="sound-row">
					<select class="control" bind:value={draft.notificationSound}>
						{#each soundOptions as option (option.value)}
							<option value={option.value}>{option.label}</option>
						{/each}
					</select>
					<button
						type="button"
						class="icon-btn"
						class:active={previewingSound === draft.notificationSound &&
							draft.notificationSound !== 'none'}
						onclick={() => previewSound(draft.notificationSound)}
						disabled={draft.notificationSound === 'none'}
						aria-label={previewingSound === draft.notificationSound &&
						draft.notificationSound !== 'none'
							? $i18n.t('setup.stopPreview')
							: $i18n.t('setup.playPreview')}
						title={previewingSound === draft.notificationSound && draft.notificationSound !== 'none'
							? $i18n.t('setup.stopPreview')
							: $i18n.t('setup.playPreview')}
					>
						{#if previewingSound === draft.notificationSound && draft.notificationSound !== 'none'}
							■
						{:else}
							▶
						{/if}
					</button>
				</div>
				<button type="button" class="secondary-btn" onclick={testNotification}>
					{$i18n.t('setup.test')}
				</button>
			</fieldset>
		</div>
	</section>

	<section class="section">
		<h2>{$i18n.t('setup.appearance')}</h2>
		<div class="row">
			<fieldset class="field">
				<legend>{$i18n.t('setup.theme')}</legend>
				<div class="theme-toggle">
					<button
						type="button"
						class:active={draft.theme === 'dark'}
						onclick={() => (draft.theme = 'dark')}
					>
						{$i18n.t('setup.theme.dark')}
					</button>
					<button
						type="button"
						class:active={draft.theme === 'light'}
						onclick={() => (draft.theme = 'light')}
					>
						{$i18n.t('setup.theme.light')}
					</button>
					<button
						type="button"
						class:active={draft.theme === 'system'}
						onclick={() => (draft.theme = 'system')}
					>
						{$i18n.t('setup.theme.system')}
					</button>
				</div>
			</fieldset>

			<fieldset class="field">
				<legend>{$i18n.t('setup.accent')}</legend>
				<div class="accent-row">
					{#each accentPresets as preset (preset)}
						{@const isMonochrome = preset === '#ffffff'}
						<button
							type="button"
							class="swatch"
							class:is-monochrome={isMonochrome}
							class:active={isMonochrome
								? !draft.accentColor.trim() ||
									draft.accentColor.toLowerCase() === '#ffffff' ||
									draft.accentColor.toLowerCase() === '#18181b'
								: draft.accentColor.toLowerCase() === preset.toLowerCase()}
							style="background: {isMonochrome
								? 'linear-gradient(135deg, #ffffff 50%, #18181b 50%)'
								: preset};"
							onclick={() => (draft.accentColor = preset)}
							aria-label={preset === '#ffffff'
								? $i18n.t('settings.accent.monochrome')
								: preset === '#c8a96e'
									? $i18n.t('settings.accent.gold')
									: preset === '#4ac8ff'
										? $i18n.t('settings.accent.blue')
										: preset === '#3ddc84'
											? $i18n.t('settings.accent.green')
											: preset === '#a78bfa'
												? $i18n.t('settings.accent.purple')
												: preset === '#ff6b6b'
													? $i18n.t('settings.accent.red')
													: preset === '#fb923c'
														? $i18n.t('settings.accent.orange')
														: preset}
						></button>
					{/each}
					<input
						id="accentColorPicker"
						type="color"
						bind:value={draft.accentColor}
						aria-label={$i18n.t('setup.customColor')}
						title={$i18n.t('setup.customColor')}
					/>
				</div>
			</fieldset>
		</div>
	</section>

	<footer class="footer">
		<button type="button" class="save-btn" onclick={save} disabled={isSaving}>
			{isSaving ? $i18n.t('setup.saving') : $i18n.t('setup.save')}
		</button>
	</footer>
</main>

<style>
	.setup-page {
		width: 100%;
		max-width: 780px;
		margin: 0 auto;
		padding: 56px var(--page-gutter) 48px;
		color: var(--text-primary);
		display: flex;
		flex-direction: column;
		gap: 18px;
		animation: setup-enter var(--dur-med) var(--ease-out) backwards;
	}

	@keyframes setup-enter {
		from {
			opacity: 0;
			transform: translateY(10px);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	.page-header h1 {
		margin: 0;
		font-size: 32px;
		font-weight: 800;
		letter-spacing: -0.03em;
	}

	.page-header p {
		margin: 6px 0 0;
		color: var(--text-secondary);
		font-size: 13.5px;
	}

	.feedback {
		padding: 12px 14px;
		border-radius: var(--radius-md);
		font-size: 12.5px;
	}

	.feedback.error {
		border: 1px solid rgba(239, 68, 68, 0.35);
		background: rgba(239, 68, 68, 0.1);
		color: var(--status-err);
	}

	.feedback.success {
		border: 1px solid rgba(34, 197, 94, 0.35);
		background: rgba(34, 197, 94, 0.1);
		color: var(--status-ok);
	}

	.section {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: 22px;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.section:hover {
		border-color: var(--border-hover);
	}

	.section h2 {
		margin: 0 0 16px;
		font-size: 13px;
		font-weight: 600;
		color: var(--text-secondary);
		letter-spacing: 0.01em;
	}

	.row {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 20px;
	}

	@media (max-width: 680px) {
		.row {
			grid-template-columns: 1fr;
		}
	}

	.field,
	fieldset.field {
		display: flex;
		flex-direction: column;
		gap: 8px;
		border: none;
		padding: 0;
		margin: 0;
	}

	.field label,
	fieldset.field legend {
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
	}

	.control {
		height: 38px;
		border-radius: 10px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-primary);
		padding: 0 12px;
		font-size: 13px;
		outline: none;
		transition: border-color var(--dur-fast) var(--ease-out);
	}

	.control:focus {
		border-color: var(--accent-border);
	}

	.control option {
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.mono {
		font-variant-numeric: tabular-nums;
	}

	.setup-link {
		font-size: 11.5px;
		color: var(--text-muted);
		text-decoration: none;
		width: fit-content;
		transition: color var(--dur-fast) var(--ease-out);
	}

	.setup-link:hover {
		color: var(--text-primary);
		text-decoration: underline;
	}

	.position-grid {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		grid-template-rows: repeat(3, 1fr);
		gap: 6px;
		height: 150px;
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		border-radius: 12px;
		padding: 8px;
	}

	.pos-btn {
		border: none;
		border-radius: var(--radius-pill);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		font-size: 11px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.pos-btn:hover:not(.active) {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.pos-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
		box-shadow: 0 2px 8px var(--accent-glow);
	}

	.sound-row,
	.accent-row {
		display: flex;
		gap: 8px;
		align-items: center;
		flex-wrap: wrap;
	}

	.sound-row .control {
		flex: 1;
	}

	.icon-btn {
		width: 38px;
		height: 38px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		cursor: pointer;
		flex-shrink: 0;
		transition:
			color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out);
	}

	.icon-btn.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: var(--active-bg);
	}

	.icon-btn:hover:not(:disabled):not(.active) {
		color: var(--text-primary);
		border-color: var(--border-hover);
	}

	.secondary-btn {
		align-self: flex-start;
		height: 34px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		background: var(--bg-base);
		padding: 0 14px;
		font-size: 12px;
		font-weight: 600;
		cursor: pointer;
		transition:
			color var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			background var(--dur-fast) var(--ease-out);
	}

	.secondary-btn:hover {
		color: var(--text-primary);
		border-color: var(--border-hover);
	}

	.theme-toggle {
		display: inline-flex;
		gap: 4px;
		padding: 4px;
		border-radius: var(--radius-pill);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
		width: fit-content;
	}

	.theme-toggle button {
		height: 30px;
		border-radius: var(--radius-pill);
		border: none;
		background: transparent;
		color: var(--text-secondary);
		padding: 0 14px;
		font-size: 12px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.theme-toggle button:hover:not(.active) {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.theme-toggle button.active {
		background: var(--active-bg);
		color: var(--active-text);
		font-weight: 600;
		box-shadow: 0 2px 8px var(--accent-glow);
	}

	.swatch {
		width: 24px;
		height: 24px;
		border-radius: 50%;
		border: 2px solid transparent;
		cursor: pointer;
		transition:
			transform var(--dur-fast) var(--ease-spring),
			border-color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.swatch.is-monochrome {
		border-color: var(--border-hover);
	}

	.swatch:hover {
		transform: scale(1.12);
	}

	.swatch.active {
		border-color: var(--text-primary);
		box-shadow: 0 0 0 2px var(--bg-surface);
		transform: scale(1.1);
	}

	.accent-row input[type='color'] {
		width: 32px;
		height: 32px;
		border: 1px solid var(--border-subtle);
		border-radius: 8px;
		background: transparent;
		padding: 2px;
		cursor: pointer;
	}

	.footer {
		display: flex;
		justify-content: flex-end;
		padding-top: 8px;
	}

	.save-btn {
		height: 40px;
		padding: 0 24px;
		border: 0;
		border-radius: var(--radius-pill);
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 13.5px;
		font-weight: 600;
		cursor: pointer;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.save-btn:hover:not(:disabled) {
		opacity: 0.92;
		transform: translateY(-1px);
		box-shadow: 0 4px 14px var(--accent-glow);
	}

	.save-btn:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}

	@media (prefers-reduced-motion: reduce) {
		.setup-page {
			animation: none;
		}

		.swatch:hover,
		.swatch.active,
		.save-btn:hover:not(:disabled) {
			transform: none;
		}
	}
</style>
