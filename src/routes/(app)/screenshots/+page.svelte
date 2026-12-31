<script lang="ts">
	import { invoke, convertFileSrc } from '@tauri-apps/api/core';
	import { onMount } from 'svelte';
	import { get } from 'svelte/store';
	import { fade } from 'svelte/transition';
	import FilterPills, { type FilterPillItem } from '$lib/components/FilterPills.svelte';
	import {
		librarySummary,
		getAchievementPoints,
		getRarityCssVar,
		getRarityTier7,
		type Achievement,
		type RarityTier7
	} from '$lib/stores/Games.js';
	import {
		screenshotsCache,
		loadScreenshotsCache,
		initScreenshotsListener,
		type ScreenshotItem
	} from '$lib/stores/dataCache.js';
	import { formatMediumDateTime } from '$lib/utils/dateFormat.js';
	import { i18n } from '$lib/stores/i18n.js';
	import { settings } from '$lib/stores/settings.js';
	import { steamUser } from '$lib/stores/user.js';

	type Screenshot = ScreenshotItem;
	type CaptureFilter = 'all' | 'manual' | 'auto' | 'gifs';

	let screenshots = $derived($screenshotsCache.items);
	let loading = $derived(!$screenshotsCache.loaded);
	let activeFilter = $state<CaptureFilter>('all');
	let selectedScreenshot = $state<Screenshot | null>(null);
	let shareToast = $state('');
	let brokenAchIcon = $state(false);
	let shareToastTimer: ReturnType<typeof setTimeout> | null = null;

	function isGif(screenshot: Screenshot): boolean {
		return screenshot.filename.toLowerCase().endsWith('.gif');
	}

	function safeFileSrc(path: string): string {
		if (!path) return '';
		try {
			return convertFileSrc(path);
		} catch {
			return path;
		}
	}

	const filterCounts = $derived.by(() => {
		let manual = 0;
		let auto = 0;
		let gifs = 0;
		for (const s of screenshots) {
			if (isGif(s)) {
				gifs += 1;
			} else if (s.achievement_key) {
				auto += 1;
			} else {
				manual += 1;
			}
		}
		return { all: screenshots.length, manual, auto, gifs };
	});

	const filterItems = $derived<FilterPillItem[]>([
		{ id: 'all', label: $i18n.t('screenshots.filter.all'), count: filterCounts.all },
		{ id: 'manual', label: $i18n.t('screenshots.filter.manual'), count: filterCounts.manual },
		{ id: 'auto', label: $i18n.t('screenshots.filter.auto'), count: filterCounts.auto },
		{ id: 'gifs', label: $i18n.t('screenshots.filter.gifs'), count: filterCounts.gifs }
	]);

	const SCREENSHOT_BATCH_SIZE = 48;
	let visibleLimit = $state(SCREENSHOT_BATCH_SIZE);

	const filteredScreenshots = $derived.by(() => {
		if (activeFilter === 'all') return screenshots;
		if (activeFilter === 'gifs') return screenshots.filter((s) => isGif(s));
		if (activeFilter === 'auto') {
			return screenshots.filter((s) => Boolean(s.achievement_key) && !isGif(s));
		}
		return screenshots.filter((s) => !s.achievement_key && !isGif(s));
	});

	const visibleScreenshots = $derived(
		filteredScreenshots.length > visibleLimit
			? filteredScreenshots.slice(0, visibleLimit)
			: filteredScreenshots
	);
	const hasMoreScreenshots = $derived(filteredScreenshots.length > visibleLimit);

	function observeLoadMore(node: HTMLElement) {
		if (typeof IntersectionObserver === 'undefined') return;
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((entry) => entry.isIntersecting)) {
					visibleLimit += SCREENSHOT_BATCH_SIZE;
				}
			},
			{ rootMargin: '400px 0px' }
		);
		observer.observe(node);
		return {
			destroy() {
				observer.disconnect();
			}
		};
	}

	const currentIndex = $derived(
		selectedScreenshot
			? filteredScreenshots.findIndex((s) => s.filename === selectedScreenshot!.filename)
			: -1
	);

	$effect(() => {
		void selectedScreenshot?.filename;
		brokenAchIcon = false;
	});

	$effect(() => {
		if (selectedScreenshot && currentIndex === -1) {
			selectedScreenshot = null;
		}
	});

	onMount(() => {
		initScreenshotsListener();
		void loadScreenshotsCache();

		const handleKeydown = (e: KeyboardEvent) => {
			if (!selectedScreenshot) return;
			if (e.key === 'ArrowLeft') {
				e.preventDefault();
				navigateScreenshot('prev');
			} else if (e.key === 'ArrowRight') {
				e.preventDefault();
				navigateScreenshot('next');
			} else if (e.key === 'Escape') {
				e.preventDefault();
				closeLightbox();
			}
		};
		window.addEventListener('keydown', handleKeydown);

		return () => {
			window.removeEventListener('keydown', handleKeydown);
			if (shareToastTimer) {
				clearTimeout(shareToastTimer);
				shareToastTimer = null;
			}
		};
	});

	function handleFilterChange(id: string) {
		if (id === 'all' || id === 'manual' || id === 'auto' || id === 'gifs') {
			activeFilter = id;
			visibleLimit = SCREENSHOT_BATCH_SIZE;
		}
	}

	function navigateScreenshot(direction: 'prev' | 'next') {
		if (!selectedScreenshot) return;
		const list = filteredScreenshots;
		const index = list.findIndex((s) => s.filename === selectedScreenshot!.filename);
		if (index === -1) return;

		if (direction === 'prev' && index > 0) {
			selectedScreenshot = list[index - 1];
		} else if (direction === 'next' && index < list.length - 1) {
			selectedScreenshot = list[index + 1];
		}
	}

	function getGameData(id: string | null) {
		if (!id) return null;
		return $librarySummary.byId.get(id) ?? null;
	}

	function getAchData(gameId: string | null, achKey: string | null) {
		if (!gameId || !achKey) return null;
		const game = getGameData(gameId);
		if (!game) return null;
		return game.achievements.find((a) => a.key === achKey) || null;
	}

	function getAchIndex(gameId: string | null, achKey: string | null) {
		if (!gameId || !achKey) return null;
		const game = getGameData(gameId);
		if (!game) return null;
		const unlocked = game.achievements
			.filter((a) => a.unlocked && a.unlocked_time)
			.sort((a, b) => a.unlocked_time! - b.unlocked_time!);
		const index = unlocked.findIndex((a) => a.key === achKey);
		return index >= 0 ? index + 1 : null;
	}

	function resolveRarityTier(ach: Achievement): RarityTier7 {
		if (ach.completionpercentage !== undefined && ach.completionpercentage !== null) {
			const parsed = parseFloat(String(ach.completionpercentage).replace(',', '.'));
			if (Number.isFinite(parsed)) {
				return getRarityTier7(parsed);
			}
		}
		if (!ach.rarity) return 'common';
		const normalized = ach.rarity.toLowerCase().trim();
		if (normalized.includes('mythique') || normalized.includes('mythic')) return 'mythic';
		if (normalized.includes('légendaire') || normalized.includes('legendary')) return 'legendary';
		if (normalized.includes('épique') || normalized.includes('epic')) return 'epic';
		if (normalized.includes('très rare') || normalized.includes('very rare')) return 'very-rare';
		if (normalized.includes('rare')) return 'rare';
		if (normalized.includes('peu') || normalized.includes('uncommon')) return 'uncommon';
		return 'common';
	}

	function getGameProgress(gameId: string | null) {
		if (!gameId) return { unlocked: 0, total: 0 };
		const stats = $librarySummary.statsById.get(gameId);
		if (!stats) return { unlocked: 0, total: 0 };
		return { unlocked: stats.unlockedAll, total: stats.totalAll };
	}

	function getThumbAriaLabel(screenshot: Screenshot): string {
		const game = getGameData(screenshot.game_id);
		const ach = getAchData(screenshot.game_id, screenshot.achievement_key);
		const parts = [
			game?.name || screenshot.game_id || $i18n.t('screenshots.manual'),
			ach?.name || ach?.key || '',
			formatDate(ach?.unlocked_time || screenshot.timestamp)
		].filter(Boolean);
		return parts.join(' — ');
	}

	async function deleteScreenshot(screenshot: Screenshot, event: Event) {
		event.stopPropagation();
		if (!confirm($i18n.t('screenshots.deleteConfirm'))) return;

		try {
			await invoke('delete_screenshot', { filename: screenshot.filename });
			if (selectedScreenshot?.filename === screenshot.filename) {
				selectedScreenshot = null;
			}
			await loadScreenshotsCache(true);
		} catch (e) {
			console.error('Failed to delete screenshot:', e);
		}
	}

	async function openFolder() {
		try {
			await invoke('open_screenshots_dir');
		} catch (e) {
			console.error('Failed to open folder:', e);
		}
	}

	function formatDate(timestamp: number | null | undefined) {
		if (!timestamp) return $i18n.t('screenshots.unknownDate');
		return (
			formatMediumDateTime(timestamp, $i18n.locale || 'fr-FR') || $i18n.t('screenshots.unknownDate')
		);
	}

	function selectScreenshot(screenshot: Screenshot) {
		selectedScreenshot = screenshot;
	}

	function closeLightbox() {
		selectedScreenshot = null;
	}

	function loadImg(src: string): Promise<HTMLImageElement | null> {
		return new Promise((resolve) => {
			if (!src) return resolve(null);
			const img = new Image();
			img.crossOrigin = 'anonymous';
			img.onload = () => resolve(img);
			img.onerror = () => resolve(null);
			img.src = src;
		});
	}

	async function exportShareCard(screenshot: Screenshot) {
		try {
			const W = 1280;
			const H = 720;
			const canvas = document.createElement('canvas');
			canvas.width = W;
			canvas.height = H;
			const ctx = canvas.getContext('2d');
			if (!ctx) return;

			const bgImg = await loadImg(safeFileSrc(screenshot.path));
			if (bgImg) {
				const scale = Math.max(W / bgImg.width, H / bgImg.height);
				const dw = bgImg.width * scale;
				const dh = bgImg.height * scale;
				ctx.drawImage(bgImg, (W - dw) / 2, (H - dh) / 2, dw, dh);
			} else {
				ctx.fillStyle = '#1b1b1b';
				ctx.fillRect(0, 0, W, H);
			}

			// Bottom cinematic gradient (monochrome)
			const grad = ctx.createLinearGradient(0, H * 0.44, 0, H);
			grad.addColorStop(0, 'rgba(18, 18, 18, 0)');
			grad.addColorStop(0.55, 'rgba(18, 18, 18, 0.72)');
			grad.addColorStop(1, 'rgba(18, 18, 18, 0.96)');
			ctx.fillStyle = grad;
			ctx.fillRect(0, 0, W, H);

			const game = getGameData(screenshot.game_id);
			const ach = getAchData(screenshot.game_id, screenshot.achievement_key);
			const progress = getGameProgress(screenshot.game_id);
			const user = get(steamUser);
			const isCompleted = progress.total > 0 && progress.unlocked >= progress.total;

			// Card banner at bottom (#232323 surface, hairline border)
			const bx = 48;
			const by = H - 156;
			const bw = W - 96;
			const bh = 114;

			ctx.save();
			ctx.fillStyle = 'rgba(27, 27, 27, 0.92)';
			ctx.strokeStyle = isCompleted ? 'rgba(234, 179, 8, 0.45)' : 'rgba(255, 255, 255, 0.12)';
			ctx.lineWidth = 1.5;
			ctx.beginPath();
			ctx.roundRect(bx, by, bw, bh, 18);
			ctx.fill();
			ctx.stroke();
			ctx.restore();

			// Subtle left gold accent bar on the card
			ctx.save();
			ctx.fillStyle = '#eab308';
			ctx.beginPath();
			ctx.roundRect(bx + 1, by + 22, 3, bh - 44, 2);
			ctx.fill();
			ctx.restore();

			// Achievement icon
			let textX = bx + 26;
			const achImg = ach?.icon ? await loadImg(ach.icon) : null;
			if (achImg) {
				ctx.save();
				ctx.beginPath();
				ctx.roundRect(bx + 22, by + 19, 76, 76, 12);
				ctx.clip();
				ctx.drawImage(achImg, bx + 22, by + 19, 76, 76);
				ctx.restore();
				textX = bx + 116;
			}

			const rightReserve = 240;
			const maxTextWidth = bx + bw - rightReserve - textX;

			// Game title + date
			ctx.fillStyle = '#eab308';
			ctx.font = '700 13px "Inter", "Segoe UI", system-ui, sans-serif';
			const headerLine = `${(game?.name || screenshot.game_id || 'ACCOLADE').toUpperCase()}  ·  ${formatDate(ach?.unlocked_time || screenshot.timestamp)}`;
			ctx.fillText(headerLine, textX, by + 34, maxTextWidth);

			// Achievement name
			ctx.fillStyle = '#ffffff';
			ctx.font = '800 24px "Inter", "Segoe UI", system-ui, sans-serif';
			const achTitle = ach ? ach.name || ach.key : $i18n.t('screenshots.defaultAchTitle');
			ctx.fillText(achTitle, textX, by + 65, maxTextWidth);

			// Description & points
			ctx.fillStyle = '#a1a1aa';
			ctx.font = '500 15px "Inter", "Segoe UI", system-ui, sans-serif';
			const pts = ach ? `+${getAchievementPoints(ach)} G` : '';
			const pct = ach?.completionpercentage
				? `${parseFloat(ach.completionpercentage).toFixed(1)}%`
				: '';
			const subLine = [ach?.desc || '', pct, pts].filter(Boolean).join('  ·  ');
			ctx.fillText(subLine.slice(0, 95), textX, by + 92, maxTextWidth);

			// Right side: player + game completion + Accolade watermark
			ctx.textAlign = 'right';
			ctx.fillStyle = '#ffffff';
			ctx.font = '700 16px "Inter", "Segoe UI", system-ui, sans-serif';
			if (user?.personaname) {
				ctx.fillText(user.personaname, bx + bw - 24, by + 40, rightReserve - 24);
			}
			if (progress.total > 0) {
				ctx.fillStyle = isCompleted ? '#eab308' : '#e4e4e7';
				ctx.font = '800 18px "Inter", "Segoe UI", system-ui, sans-serif';
				ctx.fillText(
					`${progress.unlocked}/${progress.total} (${Math.round((progress.unlocked / progress.total) * 100)}%)`,
					bx + bw - 24,
					by + 68,
					rightReserve - 24
				);
			}
			ctx.fillStyle = '#71717a';
			ctx.font = '700 11px "Inter", "Segoe UI", system-ui, sans-serif';
			ctx.fillText('ACCOLADE', bx + bw - 24, by + 94);
			ctx.textAlign = 'left';

			canvas.toBlob(async (blob) => {
				if (!blob) return;
				let copied = false;
				try {
					if (navigator.clipboard && 'ClipboardItem' in window) {
						await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
						copied = true;
					}
				} catch {
					copied = false;
				}
				const url = URL.createObjectURL(blob);
				const a = document.createElement('a');
				a.href = url;
				a.download = `accolade-card-${screenshot.filename.replace(/\.(png|gif)$/i, '')}.png`;
				a.click();
				URL.revokeObjectURL(url);
				shareToast = copied
					? $i18n.t('screenshots.toastCopiedAndDownloaded')
					: $i18n.t('screenshots.toastDownloaded');
				if (shareToastTimer) clearTimeout(shareToastTimer);
				shareToastTimer = setTimeout(() => {
					shareToast = '';
					shareToastTimer = null;
				}, 3000);
			}, 'image/png');
		} catch (e) {
			console.error('Failed to generate share card:', e);
		}
	}
</script>

<div class="captures-page">
	<header class="page-header">
		<div class="header-titles">
			<h1>{$i18n.t('nav.captures')}</h1>
			<p class="subtitle tabular-nums">
				{filteredScreenshots.length}
				{filteredScreenshots.length === 1
					? $i18n.t('screenshots.countSingular')
					: $i18n.t('screenshots.countPlural')}
			</p>
		</div>
	</header>

	<div class="toolbar">
		<FilterPills
			items={filterItems}
			activeId={activeFilter}
			onchange={handleFilterChange}
			ariaLabel={$i18n.t('nav.captures')}
		/>

		<button type="button" class="folder-btn" onclick={openFolder}>
			<svg
				width="15"
				height="15"
				viewBox="0 0 24 24"
				fill="none"
				stroke="currentColor"
				stroke-width="2"
				stroke-linecap="round"
				stroke-linejoin="round"
				aria-hidden="true"
			>
				<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z" />
			</svg>
			<span>{$i18n.t('screenshots.openFolder')}</span>
		</button>
	</div>

	{#if loading}
		<div class="state-shell" aria-busy="true">
			<div class="spinner"></div>
		</div>
	{:else if screenshots.length === 0}
		<div class="state-shell empty-state">
			<div class="empty-icon" aria-hidden="true">
				<svg
					width="44"
					height="44"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="1.5"
				>
					<rect x="3" y="3" width="18" height="18" rx="3" ry="3" />
					<circle cx="8.5" cy="8.5" r="1.5" />
					<polyline points="21 15 16 10 5 21" />
				</svg>
			</div>
			<h2>{$i18n.t('screenshots.emptyTitle')}</h2>
			<p class="empty-desc">{$i18n.t('screenshots.emptyDesc')}</p>
			<p class="hint">
				{$i18n.t('screenshots.hintPrefix')}
				<kbd>{$settings.screenshotShortcut || 'F12'}</kbd>
				{$i18n.t('screenshots.hintSuffix')}
			</p>
		</div>
	{:else if filteredScreenshots.length === 0}
		<div class="state-shell empty-state">
			<h2>{$i18n.t('screenshots.emptyTitle')}</h2>
			<button type="button" class="reset-btn" onclick={() => (activeFilter = 'all')}>
				{$i18n.t('games.reset')}
			</button>
		</div>
	{:else}
		<div class="screenshot-grid">
			{#each visibleScreenshots as screenshot (screenshot.filename)}
				<button
					type="button"
					class="thumb-card"
					onclick={() => selectScreenshot(screenshot)}
					aria-label={getThumbAriaLabel(screenshot)}
				>
					<img src={safeFileSrc(screenshot.path)} alt="" loading="lazy" decoding="async" />
					{#if isGif(screenshot)}
						<span class="thumb-gif-badge" aria-hidden="true">GIF</span>
					{/if}
					{#if screenshot.game_id}
						{@const thumbGame = getGameData(screenshot.game_id)}
						{@const thumbAch = getAchData(screenshot.game_id, screenshot.achievement_key)}
						<span class="thumb-scrim" aria-hidden="true">
							<span class="thumb-caption-title">
								{thumbAch?.name || thumbAch?.key || thumbGame?.name || screenshot.game_id}
							</span>
							{#if thumbAch && thumbGame?.name}
								<span class="thumb-caption-sub">{thumbGame.name}</span>
							{/if}
						</span>
					{/if}
				</button>
			{/each}
		</div>
		{#if hasMoreScreenshots}
			<div class="load-more-sentinel" aria-hidden="true" use:observeLoadMore></div>
		{/if}
	{/if}
</div>

{#if selectedScreenshot}
	{@const game = getGameData(selectedScreenshot.game_id)}
	{@const ach = getAchData(selectedScreenshot.game_id, selectedScreenshot.achievement_key)}
	{@const achIndex = getAchIndex(selectedScreenshot.game_id, selectedScreenshot.achievement_key)}
	{@const progress = getGameProgress(selectedScreenshot.game_id)}
	{@const isCompleted = progress.total > 0 && progress.unlocked >= progress.total}
	{@const rarityTier = ach ? resolveRarityTier(ach) : null}
	{@const rarityColor = rarityTier ? getRarityCssVar(rarityTier) : null}

	<div
		class="lightbox"
		role="dialog"
		aria-modal="true"
		aria-label={selectedScreenshot.filename}
		out:fade={{ duration: 130 }}
	>
		<button
			type="button"
			class="lightbox-backdrop"
			aria-label={$i18n.t('button.close')}
			onclick={closeLightbox}
		></button>

		<div class="lightbox-stage">
			{#key selectedScreenshot.path}
				<img
					class="lightbox-img"
					src={safeFileSrc(selectedScreenshot.path)}
					alt={selectedScreenshot.filename}
					decoding="async"
				/>
			{/key}
		</div>

		<div class="lightbox-bar-wrap">
			{#if shareToast}
				<div class="share-toast" role="status" aria-live="polite" out:fade={{ duration: 140 }}>
					{shareToast}
				</div>
			{/if}

			<div class="lightbox-bar">
				<div class="bar-nav">
					<button
						type="button"
						class="icon-btn"
						disabled={currentIndex <= 0}
						onclick={() => navigateScreenshot('prev')}
						aria-label={$i18n.t('stats.previous')}
						title={$i18n.t('stats.previous')}
					>
						<svg
							width="16"
							height="16"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path d="M15 18l-6-6 6-6" />
						</svg>
					</button>

					<span class="nav-counter tabular-nums">
						{currentIndex + 1} / {filteredScreenshots.length}
					</span>

					<button
						type="button"
						class="icon-btn"
						disabled={currentIndex >= filteredScreenshots.length - 1}
						onclick={() => navigateScreenshot('next')}
						aria-label={$i18n.t('stats.next')}
						title={$i18n.t('stats.next')}
					>
						<svg
							width="16"
							height="16"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path d="M9 18l6-6-6-6" />
						</svg>
					</button>
				</div>

				<div class="bar-divider" aria-hidden="true"></div>

				<div class="bar-meta">
					{#if selectedScreenshot.game_id}
						{#if ach}
							<div class="meta-thumb-wrap">
								{#if ach.icon && !brokenAchIcon}
									<img
										class="meta-icon"
										class:has-rarity-glow={Boolean(rarityColor)}
										data-rarity={rarityTier}
										style:--rarity-color={rarityColor}
										src={ach.icon}
										alt={ach.name || $i18n.t('screenshots.achievementIconAlt')}
										onerror={() => (brokenAchIcon = true)}
									/>
								{:else if game?.steamgrid_icon_url || game?.game_icon}
									<img
										class="meta-icon"
										class:has-rarity-glow={Boolean(rarityColor)}
										data-rarity={rarityTier}
										style:--rarity-color={rarityColor}
										src={game.steamgrid_icon_url || game.game_icon}
										alt={game?.name || $i18n.t('screenshots.gameIconAlt')}
									/>
								{:else}
									<div
										class="meta-icon meta-icon-fallback"
										class:has-rarity-glow={Boolean(rarityColor)}
										data-rarity={rarityTier}
										style:--rarity-color={rarityColor}
										aria-hidden="true"
									>
										<svg
											width="14"
											height="14"
											viewBox="0 0 24 24"
											fill="none"
											stroke="currentColor"
											stroke-width="2"
											stroke-linecap="round"
											stroke-linejoin="round"
										>
											<path
												d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.66V17c0 .55.47.98.97 1.21C11.47 18.44 12 19 12 19s.53-.56 1.03-.79c.5-.23.97-.66.97-1.21v-2.34M7 2h10a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1Z"
											/>
										</svg>
									</div>
								{/if}
							</div>

							<div class="meta-copy">
								<div class="meta-top">
									<span class="meta-title">{ach.name || ach.key}</span>
									{#if rarityColor}
										<span
											class="rarity-dot"
											style="background: {rarityColor};"
											title={ach.rarity || ''}
										></span>
									{/if}
									{#if ach.completionpercentage}
										<span class="meta-pct tabular-nums">
											{parseFloat(ach.completionpercentage).toFixed(1)}%
										</span>
									{/if}
									{#if achIndex}
										<span class="meta-pill tabular-nums">
											{$i18n.t('screenshots.achievementNumber', { count: achIndex })}
										</span>
									{/if}
								</div>
								<div class="meta-sub">
									<span class="meta-game">{game?.name || selectedScreenshot.game_id}</span>
									<span class="meta-sep" aria-hidden="true">·</span>
									<span class="meta-date tabular-nums">
										{formatDate(ach.unlocked_time || selectedScreenshot.timestamp)}
									</span>
									{#if progress.total > 0}
										<span class="meta-sep" aria-hidden="true">·</span>
										<span class="meta-progress tabular-nums" class:is-completed={isCompleted}>
											{progress.unlocked}/{progress.total}
										</span>
									{/if}
								</div>
							</div>
						{:else}
							{#if game?.steamgrid_icon_url || game?.game_icon}
								<img
									class="meta-icon"
									src={game.steamgrid_icon_url || game.game_icon}
									alt={game?.name || $i18n.t('screenshots.gameIconAlt')}
								/>
							{/if}
							<div class="meta-copy">
								<div class="meta-top">
									<span class="meta-title">{game?.name || selectedScreenshot.game_id}</span>
									{#if selectedScreenshot.achievement_key}
										<span class="meta-pill">{selectedScreenshot.achievement_key}</span>
									{/if}
								</div>
								<div class="meta-sub">
									<span class="meta-date tabular-nums">
										{formatDate(selectedScreenshot.timestamp)}
									</span>
									{#if progress.total > 0}
										<span class="meta-sep" aria-hidden="true">·</span>
										<span class="meta-progress tabular-nums" class:is-completed={isCompleted}>
											{progress.unlocked}/{progress.total}
										</span>
									{/if}
								</div>
							</div>
						{/if}
					{:else}
						<div class="meta-copy">
							<div class="meta-top">
								<span class="meta-title">{$i18n.t('screenshots.manual')}</span>
							</div>
							<div class="meta-sub">
								<span class="meta-date tabular-nums">
									{formatDate(selectedScreenshot.timestamp)}
								</span>
							</div>
						</div>
					{/if}
				</div>

				<div class="bar-actions">
					<button
						type="button"
						class="cta-btn"
						onclick={() => exportShareCard(selectedScreenshot!)}
					>
						<svg
							width="14"
							height="14"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path d="M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8" />
							<polyline points="16 6 12 2 8 6" />
							<line x1="12" y1="2" x2="12" y2="15" />
						</svg>
						<span>{$i18n.t('screenshots.shareCard')}</span>
					</button>

					<button
						type="button"
						class="icon-btn delete-btn"
						onclick={(e) => deleteScreenshot(selectedScreenshot!, e)}
						aria-label={$i18n.t('button.remove')}
						title={$i18n.t('button.remove')}
					>
						<svg
							width="15"
							height="15"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<path
								d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"
							/>
						</svg>
					</button>

					<button
						type="button"
						class="icon-btn close-btn"
						onclick={closeLightbox}
						aria-label={$i18n.t('button.close')}
						title={$i18n.t('button.close')}
					>
						<svg
							width="15"
							height="15"
							viewBox="0 0 24 24"
							fill="none"
							stroke="currentColor"
							stroke-width="2.2"
							stroke-linecap="round"
							stroke-linejoin="round"
							aria-hidden="true"
						>
							<line x1="18" y1="6" x2="6" y2="18" />
							<line x1="6" y1="6" x2="18" y2="18" />
						</svg>
					</button>
				</div>
			</div>
		</div>
	</div>
{/if}

<style>
	.captures-page {
		width: 100%;
		max-width: var(--page-max);
		margin: 0 auto;
		padding: var(--topbar-clearance) var(--page-gutter) 56px;
		display: flex;
		flex-direction: column;
		gap: 24px;
		flex: 1;
	}

	.page-header {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: 16px;
	}

	.header-titles {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.page-header h1 {
		font-size: clamp(28px, 3vw, 36px);
		font-weight: 800;
		letter-spacing: -0.03em;
		line-height: 1.1;
		color: var(--text-primary);
		margin: 0;
	}

	.subtitle {
		font-size: 13px;
		font-weight: 500;
		color: var(--text-muted);
		margin: 0;
	}

	.toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 16px;
		flex-wrap: wrap;
	}

	.folder-btn {
		display: inline-flex;
		align-items: center;
		gap: 8px;
		height: 38px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: 13px;
		font-weight: 500;
		cursor: pointer;
		white-space: nowrap;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.folder-btn:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	.folder-btn:active {
		transform: translateY(0) scale(0.98);
	}

	/* ── Loading & Empty States ── */
	.state-shell {
		flex: 1;
		min-height: 360px;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		text-align: center;
		gap: 12px;
		color: var(--text-muted);
	}

	.spinner {
		width: 32px;
		height: 32px;
		border: 2px solid var(--border-subtle);
		border-top-color: var(--accent);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	.empty-icon {
		color: var(--text-muted);
		opacity: 0.5;
		margin-bottom: 4px;
	}

	.empty-state h2 {
		font-size: 18px;
		font-weight: 700;
		color: var(--text-primary);
		margin: 0;
	}

	.empty-desc {
		font-size: 13px;
		color: var(--text-secondary);
		max-width: 380px;
		margin: 0;
	}

	.hint {
		font-size: 12.5px;
		color: var(--text-muted);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		padding: 8px 14px;
		border-radius: var(--radius-pill);
		margin-top: 6px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	kbd {
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-hover);
		border-radius: 6px;
		padding: 1px 7px;
		font-family: inherit;
		font-size: 11.5px;
		font-weight: 700;
		color: var(--text-primary);
	}

	.reset-btn {
		margin-top: 4px;
		height: 34px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-primary);
		font-size: 13px;
		font-weight: 600;
		cursor: pointer;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.reset-btn:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
		transform: translateY(-1px);
	}

	.reset-btn:active {
		transform: translateY(0) scale(0.98);
	}

	/* ── Clean 16:9 Pure Image Gallery ── */
	.screenshot-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
		gap: 16px;
		align-content: start;
	}

	.thumb-card {
		position: relative;
		display: block;
		width: 100%;
		aspect-ratio: 16 / 9;
		padding: 0;
		margin: 0;
		border-radius: 12px;
		overflow: hidden;
		background: var(--bg-floating-solid);
		border: 1px solid var(--border-subtle);
		cursor: pointer;
		content-visibility: auto;
		contain-intrinsic-size: 320px 180px;
		transition:
			border-color var(--dur-med) var(--ease-out),
			box-shadow var(--dur-med) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.load-more-sentinel {
		width: 100%;
		height: 1px;
		pointer-events: none;
	}

	.thumb-card:hover {
		border-color: color-mix(in srgb, var(--accent) 48%, transparent);
		box-shadow: var(--shadow-cover);
	}

	.thumb-card:active {
		transform: scale(0.985);
	}

	.thumb-card img {
		display: block;
		width: 100%;
		height: 100%;
		object-fit: cover;
		transition: transform var(--dur-slow) var(--ease-out);
		will-change: transform;
	}

	.thumb-card:hover img,
	.thumb-card:focus-visible img {
		transform: scale(1.04);
	}

	.thumb-gif-badge {
		position: absolute;
		top: 8px;
		left: 8px;
		z-index: 2;
		display: inline-flex;
		align-items: center;
		height: 20px;
		padding: 0 7px;
		border-radius: var(--radius-pill);
		background: rgba(14, 14, 16, 0.78);
		backdrop-filter: blur(8px);
		-webkit-backdrop-filter: blur(8px);
		border: 1px solid rgba(255, 255, 255, 0.16);
		color: #ffffff;
		font-size: 10px;
		font-weight: 700;
		letter-spacing: 0.05em;
		font-variant-numeric: tabular-nums;
		pointer-events: none;
	}

	.thumb-scrim {
		position: absolute;
		inset: auto 0 0 0;
		z-index: 1;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 1px;
		padding: 28px 12px 10px;
		background: linear-gradient(180deg, transparent 0%, rgba(10, 10, 12, 0.84) 100%);
		text-align: left;
		opacity: 0;
		pointer-events: none;
		transition: opacity var(--dur-med) var(--ease-out);
	}

	.thumb-card:hover .thumb-scrim,
	.thumb-card:focus-visible .thumb-scrim {
		opacity: 1;
	}

	.thumb-caption-title {
		max-width: 100%;
		font-size: 12px;
		font-weight: 600;
		color: #ffffff;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.thumb-caption-sub {
		max-width: 100%;
		font-size: 11px;
		font-weight: 500;
		color: rgba(255, 255, 255, 0.74);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* ── Minimalist Lightbox ── */
	@keyframes fadeIn {
		from {
			opacity: 0;
		}
		to {
			opacity: 1;
		}
	}

	@keyframes lightboxZoomIn {
		from {
			opacity: 0;
			transform: scale(0.96);
		}
		to {
			opacity: 1;
			transform: scale(1);
		}
	}

	@keyframes barSlideUp {
		from {
			opacity: 0;
			transform: translateY(16px);
		}
		to {
			opacity: 1;
			transform: translateY(0);
		}
	}

	@keyframes toastPopIn {
		from {
			opacity: 0;
			transform: translateY(8px) scale(0.94);
		}
		to {
			opacity: 1;
			transform: translateY(0) scale(1);
		}
	}

	.lightbox {
		position: fixed;
		inset: 0;
		z-index: 2000;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 14px;
		padding: 24px 24px 22px;
		background: rgba(10, 10, 10, 0.88);
		backdrop-filter: blur(22px);
		-webkit-backdrop-filter: blur(22px);
		animation: fadeIn var(--dur-fast) var(--ease-out);
	}

	.lightbox-backdrop {
		position: absolute;
		inset: 0;
		border: 0;
		padding: 0;
		margin: 0;
		background: transparent;
		cursor: default;
	}

	.lightbox-stage {
		position: relative;
		z-index: 1;
		flex: 1;
		min-height: 0;
		min-width: 0;
		width: 100%;
		max-width: min(94vw, 1600px);
		display: flex;
		align-items: center;
		justify-content: center;
		pointer-events: none;
	}

	.lightbox-img {
		display: block;
		max-width: 100%;
		max-height: 100%;
		width: auto;
		height: auto;
		object-fit: contain;
		border-radius: 12px;
		box-shadow: var(--shadow-modal);
		border: 1px solid rgba(255, 255, 255, 0.12);
		background: #121212;
		pointer-events: auto;
		animation: lightboxZoomIn var(--dur-med) var(--ease-out) both;
	}

	.lightbox-bar-wrap {
		position: relative;
		z-index: 2;
		flex-shrink: 0;
		width: min(1040px, 100%);
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
		pointer-events: none;
	}

	.share-toast {
		padding: 5px 14px;
		border-radius: var(--radius-pill);
		background: var(--bg-surface);
		border: 1px solid color-mix(in srgb, var(--status-ok) 35%, transparent);
		color: var(--status-ok);
		font-size: 12px;
		font-weight: 600;
		box-shadow: var(--shadow-floating);
		pointer-events: auto;
		animation: toastPopIn var(--dur-med) var(--ease-spring);
	}

	.lightbox-bar {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 10px 14px;
		border-radius: 16px;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		box-shadow: var(--shadow-modal);
		pointer-events: auto;
		animation: barSlideUp var(--dur-med) var(--ease-out) both;
	}

	.bar-nav {
		display: flex;
		align-items: center;
		gap: 6px;
		flex-shrink: 0;
	}

	.nav-counter {
		min-width: 48px;
		text-align: center;
		font-size: 12px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.bar-divider {
		width: 1px;
		height: 28px;
		background: var(--border-subtle);
		flex-shrink: 0;
	}

	.bar-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 10px;
	}

	.meta-thumb-wrap {
		flex-shrink: 0;
	}

	.meta-icon {
		display: block;
		width: 34px;
		height: 34px;
		border-radius: 8px;
		object-fit: cover;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		flex-shrink: 0;
		transition:
			transform var(--dur-fast) var(--ease-spring),
			border-color var(--dur-fast) var(--ease-out),
			box-shadow var(--dur-med) var(--ease-out);
	}

	.meta-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 48%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 34%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.meta-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 26%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 16%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 12%, transparent);
	}

	.meta-icon.has-rarity-glow[data-rarity='epic'],
	.meta-icon.has-rarity-glow[data-rarity='legendary'],
	.meta-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 62%, transparent);
		box-shadow:
			0 0 14px color-mix(in srgb, var(--rarity-color) 42%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 28%, transparent);
	}

	.meta-thumb-wrap:hover .meta-icon.has-rarity-glow {
		transform: scale(1.05);
		box-shadow:
			0 0 16px color-mix(in srgb, var(--rarity-color) 46%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 32%, transparent);
	}

	.meta-thumb-wrap:hover .meta-icon.has-rarity-glow[data-rarity='common'] {
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 24%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.meta-thumb-wrap:hover .meta-icon.has-rarity-glow[data-rarity='epic'],
	.meta-thumb-wrap:hover .meta-icon.has-rarity-glow[data-rarity='legendary'],
	.meta-thumb-wrap:hover .meta-icon.has-rarity-glow[data-rarity='mythic'] {
		box-shadow:
			0 0 18px color-mix(in srgb, var(--rarity-color) 54%, transparent),
			0 0 7px color-mix(in srgb, var(--rarity-color) 38%, transparent);
	}

	.meta-icon-fallback {
		display: flex;
		align-items: center;
		justify-content: center;
		color: var(--text-secondary);
	}

	.meta-copy {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.meta-top {
		display: flex;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}

	.meta-title {
		font-size: 13.5px;
		font-weight: 700;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.meta-pct {
		font-size: 11.5px;
		font-weight: 600;
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.meta-pill {
		font-size: 10.5px;
		font-weight: 600;
		color: var(--text-secondary);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-pill);
		padding: 1px 8px;
		white-space: nowrap;
		flex-shrink: 0;
	}

	.meta-sub {
		display: flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		font-size: 12px;
		color: var(--text-muted);
	}

	.meta-game {
		color: var(--text-secondary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.meta-sep {
		opacity: 0.5;
		flex-shrink: 0;
	}

	.meta-date {
		white-space: nowrap;
		flex-shrink: 0;
	}

	.meta-progress {
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.meta-progress.is-completed {
		color: var(--gold);
	}

	.bar-actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex-shrink: 0;
	}

	.cta-btn {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		height: 34px;
		padding: 0 16px;
		border-radius: var(--radius-pill);
		border: none;
		background: var(--active-bg);
		color: var(--active-text);
		font-size: 12.5px;
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition:
			opacity var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-spring),
			box-shadow var(--dur-fast) var(--ease-out);
	}

	.cta-btn:hover {
		opacity: 0.92;
		transform: translateY(-1px);
		box-shadow: 0 6px 18px var(--accent-glow);
	}

	.cta-btn:active {
		transform: translateY(0) scale(0.98);
	}

	.icon-btn {
		width: 34px;
		height: 34px;
		border-radius: 50%;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-elevated);
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
		transition:
			background var(--dur-fast) var(--ease-out),
			border-color var(--dur-fast) var(--ease-out),
			color var(--dur-fast) var(--ease-out),
			transform var(--dur-fast) var(--ease-out);
	}

	.icon-btn:hover:not(:disabled) {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
		transform: translateY(-1px);
	}

	.icon-btn:active:not(:disabled) {
		transform: scale(0.95);
	}

	.icon-btn:disabled {
		opacity: 0.3;
		cursor: not-allowed;
	}

	.delete-btn:hover:not(:disabled) {
		background: color-mix(in srgb, var(--status-err) 14%, transparent);
		border-color: color-mix(in srgb, var(--status-err) 35%, transparent);
		color: var(--status-err);
	}

	@media (max-width: 760px) {
		.lightbox {
			padding: 16px 14px 16px;
		}

		.lightbox-bar {
			flex-wrap: wrap;
			gap: 10px;
		}

		.bar-divider {
			display: none;
		}

		.bar-meta {
			order: 3;
			flex-basis: 100%;
		}

		.bar-actions {
			margin-left: auto;
		}
	}

	@media (prefers-reduced-transparency: reduce) {
		.thumb-gif-badge {
			background: rgba(14, 14, 16, 0.94);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}

		.lightbox {
			background: rgba(10, 10, 10, 0.96);
			backdrop-filter: none;
			-webkit-backdrop-filter: none;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.spinner,
		.lightbox,
		.lightbox-img,
		.lightbox-bar,
		.share-toast {
			animation: none;
		}

		.folder-btn,
		.reset-btn,
		.thumb-card,
		.thumb-card img,
		.thumb-scrim,
		.meta-icon,
		.cta-btn,
		.icon-btn {
			transition: none;
		}

		.folder-btn:hover,
		.reset-btn:hover,
		.thumb-card:hover img,
		.thumb-card:focus-visible img,
		.meta-thumb-wrap:hover .meta-icon.has-rarity-glow,
		.cta-btn:hover,
		.icon-btn:hover:not(:disabled) {
			transform: none;
		}
	}
</style>
