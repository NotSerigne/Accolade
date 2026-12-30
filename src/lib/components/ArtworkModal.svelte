<script lang="ts">
	// src/lib/components/ArtworkModal.svelte
	import { convertFileSrc } from '@tauri-apps/api/core';
	import { open } from '@tauri-apps/plugin-dialog';
	import type { Game } from '$lib/stores/Games.js';
	import { customArtwork, setGameArtwork, resetGameArtwork } from '$lib/stores/customArtwork.js';
	import { i18n } from '$lib/stores/i18n.js';

	interface Props {
		game: Game;
		onclose: () => void;
	}

	let { game, onclose }: Props = $props();

	let current = $derived($customArtwork[game.id] ?? {});
	let heroUrl = $state('');
	let coverUrl = $state('');
	let logoUrl = $state('');

	$effect(() => {
		heroUrl = current.heroUrl ?? '';
		coverUrl = current.coverUrl ?? '';
		logoUrl = current.logoUrl ?? '';
	});

	async function pickLocalImage(target: 'hero' | 'cover' | 'logo') {
		try {
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }]
			});
			if (typeof selected === 'string' && selected.trim()) {
				const assetUrl = convertFileSrc(selected);
				if (target === 'hero') heroUrl = assetUrl;
				else if (target === 'cover') coverUrl = assetUrl;
				else logoUrl = assetUrl;
			}
		} catch (e) {
			console.error('Artwork file picker failed:', e);
		}
	}

	function handleSave() {
		setGameArtwork(game.id, { heroUrl, coverUrl, logoUrl });
		onclose();
	}

	function handleReset() {
		resetGameArtwork(game.id);
		heroUrl = '';
		coverUrl = '';
		logoUrl = '';
		onclose();
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			onclose();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="modal-overlay">
	<button
		type="button"
		class="modal-backdrop"
		aria-label={$i18n.t('button.close')}
		onclick={onclose}
	></button>
	<div class="modal-card" role="dialog" aria-modal="true" aria-labelledby="artwork-modal-title">
		<header class="modal-header">
			<div>
				<h2 id="artwork-modal-title">{$i18n.t('artwork.title')}</h2>
				<p class="modal-sub">{game.name || game.id}</p>
			</div>
			<button
				type="button"
				class="close-btn"
				aria-label={$i18n.t('button.close')}
				onclick={onclose}
			>
				<svg
					width="16"
					height="16"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
				>
					<line x1="18" y1="6" x2="6" y2="18" />
					<line x1="6" y1="6" x2="18" y2="18" />
				</svg>
			</button>
		</header>

		<div class="modal-body">
			<div class="field">
				<label for="art-hero">{$i18n.t('artwork.heroBg')}</label>
				<div class="field-row">
					<input
						id="art-hero"
						type="text"
						class="text-input"
						placeholder={$i18n.t('artwork.urlPlaceholder')}
						bind:value={heroUrl}
					/>
					<button type="button" class="pill-ghost" onclick={() => void pickLocalImage('hero')}>
						{$i18n.t('artwork.pickFile')}
					</button>
				</div>
				{#if heroUrl.trim()}
					<div class="preview hero-preview">
						<img src={heroUrl} alt="" />
					</div>
				{/if}
			</div>

			<div class="field">
				<label for="art-cover">{$i18n.t('artwork.cover')}</label>
				<div class="field-row">
					<input
						id="art-cover"
						type="text"
						class="text-input"
						placeholder={$i18n.t('artwork.urlPlaceholder')}
						bind:value={coverUrl}
					/>
					<button type="button" class="pill-ghost" onclick={() => void pickLocalImage('cover')}>
						{$i18n.t('artwork.pickFile')}
					</button>
				</div>
				{#if coverUrl.trim()}
					<div class="preview cover-preview">
						<img src={coverUrl} alt="" />
					</div>
				{/if}
			</div>

			<div class="field">
				<label for="art-logo">{$i18n.t('artwork.logo')}</label>
				<div class="field-row">
					<input
						id="art-logo"
						type="text"
						class="text-input"
						placeholder={$i18n.t('artwork.urlPlaceholder')}
						bind:value={logoUrl}
					/>
					<button type="button" class="pill-ghost" onclick={() => void pickLocalImage('logo')}>
						{$i18n.t('artwork.pickFile')}
					</button>
				</div>
				{#if logoUrl.trim()}
					<div class="preview logo-preview">
						<img src={logoUrl} alt="" />
					</div>
				{/if}
			</div>
		</div>

		<footer class="modal-footer">
			<button type="button" class="pill-ghost" onclick={handleReset}>
				{$i18n.t('artwork.reset')}
			</button>
			<div class="footer-right">
				<button type="button" class="pill-ghost" onclick={onclose}>
					{$i18n.t('game.cancel')}
				</button>
				<button type="button" class="pill-primary" onclick={handleSave}>
					{$i18n.t('button.save')}
				</button>
			</div>
		</footer>
	</div>
</div>

<style>
	.modal-overlay {
		position: fixed;
		inset: 0;
		z-index: 1200;
		background: rgba(0, 0, 0, 0.68);
		backdrop-filter: blur(12px);
		-webkit-backdrop-filter: blur(12px);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
	}

	.modal-backdrop {
		position: absolute;
		inset: 0;
		border: 0;
		background: transparent;
		cursor: default;
	}

	.modal-card {
		position: relative;
		z-index: 1;
		width: min(560px, 100%);
		max-height: 88vh;
		overflow-y: auto;
		background: var(--bg-surface);
		border: 1px solid var(--border-hover);
		border-radius: 18px;
		box-shadow: var(--shadow-modal);
		display: flex;
		flex-direction: column;
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
		padding: 20px 24px 16px;
		border-bottom: 1px solid var(--border-subtle);
	}

	.modal-header h2 {
		font-size: 18px;
		font-weight: 700;
		color: var(--text-primary);
		margin: 0;
	}

	.modal-sub {
		font-size: 12.5px;
		color: var(--text-muted);
		margin-top: 2px;
	}

	.close-btn {
		width: 32px;
		height: 32px;
		border-radius: 50%;
		border: none;
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
	}

	.close-btn:hover {
		color: var(--text-primary);
	}

	.modal-body {
		padding: 20px 24px;
		display: flex;
		flex-direction: column;
		gap: 18px;
	}

	.field {
		display: flex;
		flex-direction: column;
		gap: 8px;
	}

	.field label {
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.field-row {
		display: flex;
		gap: 8px;
	}

	.text-input {
		flex: 1;
		min-width: 0;
		height: 38px;
		padding: 0 12px;
		border-radius: 10px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-primary);
		font-size: 13px;
		outline: none;
	}

	.text-input:focus {
		border-color: var(--border-hover);
	}

	.preview {
		border-radius: 10px;
		overflow: hidden;
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
	}

	.hero-preview {
		height: 110px;
		width: 100%;
	}

	.hero-preview img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.cover-preview {
		width: 84px;
		aspect-ratio: 2 / 3;
	}

	.cover-preview img {
		width: 100%;
		height: 100%;
		object-fit: cover;
	}

	.logo-preview {
		padding: 12px;
		height: 76px;
		display: flex;
		align-items: center;
		justify-content: flex-start;
	}

	.logo-preview img {
		max-height: 52px;
		max-width: 100%;
		object-fit: contain;
	}

	.modal-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		padding: 16px 24px 20px;
		border-top: 1px solid var(--border-subtle);
	}

	.footer-right {
		display: flex;
		gap: 8px;
	}

	.pill-ghost,
	.pill-primary {
		height: 36px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		font-size: 13px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background 0.16s var(--ease-out),
			color 0.16s var(--ease-out);
	}

	.pill-ghost {
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-secondary);
	}

	.pill-ghost:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.pill-primary {
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
	}

	.pill-primary:hover {
		opacity: 0.9;
	}
</style>
