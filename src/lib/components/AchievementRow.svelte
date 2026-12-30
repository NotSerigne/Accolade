<script lang="ts">
	// src/lib/components/AchievementRow.svelte
	import { untrack } from 'svelte';
	import {
		ACHIEVEMENT_TAG_KEYS,
		getAchievementPoints,
		getRarityCssVar,
		getRarityTier7,
		getRarityTierIndex,
		normalizeAchievementTags,
		type Achievement,
		type AchievementTagKey
	} from '$lib/stores/Games.js';
	import { i18n, rarityLabelByIndex } from '$lib/stores/i18n.js';

	interface Props {
		ach: Achievement;
		variant?: 'card' | 'compact';
		subtitle?: string;
		fallbackIcon?: string;
		isArchived?: boolean;
		revealed?: boolean;
		pinned?: boolean;
		copied?: boolean;
		menuOpen?: boolean;
		editingAch?: boolean;
		editingMeta?: boolean;
		savingAchEdit?: boolean;
		savingMetaNote?: boolean;
		globalHighlight?: string;
		isFlashing?: boolean;
		tagLabels?: Record<AchievementTagKey, string>;
		trackRow?: (node: HTMLElement, key: string) => { destroy: () => void };
		onclick?: () => void;
		onTogglePin?: (key: string) => void;
		onToggleMenu?: (key: string) => void;
		onCloseMenu?: () => void;
		onOpenAchEditor?: (ach: Achievement) => void;
		onCloseAchEditor?: () => void;
		onSaveAchEdit?: (key: string, unlocked: boolean, dateTime: string) => void;
		onOpenMetaEditor?: (ach: Achievement) => void;
		onCloseMetaEditor?: () => void;
		onSaveNote?: (key: string, note: string) => void;
		onClearNote?: (key: string) => void;
		onToggleTag?: (ach: Achievement, tag: AchievementTagKey) => void;
		onCopyName?: (name: string, key: string) => void;
		onFindGuide?: (name: string) => void;
	}

	let {
		ach,
		variant = 'card',
		subtitle,
		fallbackIcon = '',
		isArchived = false,
		revealed = false,
		pinned = false,
		copied = false,
		menuOpen = false,
		editingAch = false,
		editingMeta = false,
		savingAchEdit = false,
		savingMetaNote = false,
		globalHighlight = '',
		isFlashing = false,
		tagLabels,
		trackRow,
		onclick,
		onTogglePin,
		onToggleMenu,
		onCloseMenu,
		onOpenAchEditor,
		onCloseAchEditor,
		onSaveAchEdit,
		onOpenMetaEditor,
		onCloseMetaEditor,
		onSaveNote,
		onClearNote,
		onToggleTag,
		onCopyName,
		onFindGuide
	}: Props = $props();

	let iconFailed = $state(false);
	let editAchUnlocked = $state(true);
	let editAchDateTime = $state('');
	let editNoteText = $state('');

	let isUnlocked = $derived(ach.unlocked || Boolean(ach.unlocked_time));
	let isLocked = $derived(!isUnlocked);
	let isSecret = $derived(Boolean(ach.hidden));
	let isMasked = $derived(variant === 'card' && isLocked && isSecret && !revealed);

	let descText = $derived((ach.desc || '').trim());
	let noteText = $derived((ach.note ?? '').trim());
	let achTags = $derived(normalizeAchievementTags(ach.tags));
	let displayIcon = $derived(
		(isLocked && ach.icon_gray ? ach.icon_gray : ach.icon) || fallbackIcon || ''
	);

	function unixToLocalDatetimeInput(unixSecs: number | null | undefined): string {
		const d = unixSecs && unixSecs > 0 ? new Date(unixSecs * 1000) : new Date();
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
	}

	$effect(() => {
		void displayIcon;
		iconFailed = false;
	});

	$effect(() => {
		if (editingAch) {
			untrack(() => {
				editAchUnlocked = ach.unlocked || Boolean(ach.unlocked_time);
				editAchDateTime = unixToLocalDatetimeInput(ach.unlocked_time);
			});
		}
	});

	$effect(() => {
		if (editingMeta) {
			untrack(() => {
				editNoteText = ach.note ?? '';
			});
		}
	});

	let pctNum = $derived(parseFloat((ach.completionpercentage || '').replace(',', '.')));
	let hasRarityPct = $derived(Boolean(ach.completionpercentage) && Number.isFinite(pctNum));
	let rarityTier = $derived(getRarityTier7(ach.completionpercentage));
	let rarityColor = $derived(getRarityCssVar(rarityTier));
	let rarityTooltip = $derived(
		hasRarityPct
			? `${rarityLabelByIndex($i18n.language, getRarityTierIndex(rarityTier))} · +${getAchievementPoints(ach)} G`
			: ''
	);

	let isGlobalMatch = $derived(
		!isMasked &&
			Boolean(globalHighlight) &&
			(ach.name.toLowerCase().includes(globalHighlight) ||
				(ach.desc ?? '').toLowerCase().includes(globalHighlight) ||
				noteText.toLowerCase().includes(globalHighlight))
	);

	let hasProgress = $derived(
		variant === 'card' &&
			!isMasked &&
			isLocked &&
			typeof ach.max_progress === 'number' &&
			ach.max_progress > 0
	);
	let progressCur = $derived(ach.progress ?? 0);
	let progressPct = $derived(
		hasProgress && ach.max_progress
			? Math.min(Math.max((progressCur / ach.max_progress) * 100, 0), 100)
			: 0
	);

	let showCardActions = $derived(
		variant === 'card' && Boolean(onTogglePin || onOpenMetaEditor || onToggleMenu)
	);

	function formatProgressVal(n: number): string {
		return Number.isInteger(n) ? String(n) : n.toFixed(1);
	}

	function formatDate(ts: number | null): string {
		if (!ts) return '';
		return new Date(ts * 1000).toLocaleDateString($i18n.locale, {
			day: '2-digit',
			month: '2-digit',
			year: '2-digit'
		});
	}

	function formatDateTime(ts: number | null): string {
		if (!ts) return '';
		return new Date(ts * 1000).toLocaleString($i18n.locale, {
			day: '2-digit',
			month: '2-digit',
			year: 'numeric',
			hour: '2-digit',
			minute: '2-digit',
			hour12: false
		});
	}

	function attachTracker(node: HTMLElement) {
		if (!trackRow) return;
		return trackRow(node, ach.key);
	}
</script>

{#if variant === 'compact'}
	<button type="button" class="ach-compact" {onclick} use:attachTracker>
		<div class="compact-icon">
			{#if displayIcon && !iconFailed}
				<img
					src={displayIcon}
					alt={ach.name || ach.key}
					loading="lazy"
					decoding="async"
					onerror={() => (iconFailed = true)}
				/>
			{:else}
				<svg
					width="16"
					height="16"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="1.8"
					aria-hidden="true"
				>
					<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
					<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
					<path d="M4 22h16" />
					<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
				</svg>
			{/if}
		</div>
		<div class="compact-info">
			<span class="compact-name">{ach.name || ach.key}</span>
			<span class="compact-meta tabular-nums">
				{subtitle ?? ''}
				{#if ach.unlocked_time}
					{#if subtitle}·
					{/if}{formatDateTime(ach.unlocked_time)}
				{/if}
			</span>
		</div>
		{#if hasRarityPct}
			<span class="rarity-metric tabular-nums" title={rarityTooltip}>
				<span class="rarity-dot" style:background={rarityColor} aria-hidden="true"></span>
				<span>{pctNum.toFixed(1)}%</span>
			</span>
		{/if}
	</button>
{:else}
	<div
		class="ach-card"
		class:is-unlocked={isUnlocked}
		class:is-locked={isLocked}
		class:is-archived={isArchived}
		class:is-masked={isMasked}
		class:highlighted={isGlobalMatch}
		class:jump-flash={isFlashing}
		class:menu-open={menuOpen}
		class:actions-active={menuOpen || editingAch || editingMeta}
		use:attachTracker
	>
		<div class="ach-card-main">
			<div class="card-icon">
				{#if isMasked}
					<svg
						width="17"
						height="17"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						stroke-linecap="round"
						stroke-linejoin="round"
						aria-hidden="true"
					>
						<rect x="3" y="11" width="18" height="11" rx="2" ry="2" />
						<path d="M7 11V7a5 5 0 0 1 10 0v4" />
					</svg>
				{:else if displayIcon && !iconFailed}
					<img
						src={displayIcon}
						alt={ach.name || ach.key}
						class:muted={isLocked}
						loading="lazy"
						decoding="async"
						onerror={() => (iconFailed = true)}
					/>
				{:else}
					<svg
						width="17"
						height="17"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="1.8"
						aria-hidden="true"
					>
						<path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6" />
						<path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18" />
						<path d="M4 22h16" />
						<path d="M18 2H6v7a6 6 0 0 0 12 0V2Z" />
					</svg>
				{/if}
			</div>

			<div class="card-body">
				<div class="card-title-row">
					<span class="card-name" class:is-masked={isMasked}>
						{isMasked ? $i18n.t('game.secretAchievement') : ach.name || ach.key}
					</span>
					{#if pinned}
						<span class="pin-mark" aria-label={$i18n.t('hud.pin')}>
							<svg
								width="11"
								height="11"
								viewBox="0 0 24 24"
								fill="currentColor"
								aria-hidden="true"
							>
								<line x1="12" y1="17" x2="12" y2="22" stroke="currentColor" stroke-width="2.2" />
								<path
									d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
								/>
							</svg>
						</span>
					{/if}
				</div>

				{#if isMasked}
					<p class="card-desc is-masked">{$i18n.t('game.descHidden')}</p>
				{:else if descText}
					<p class="card-desc">{descText}</p>
				{/if}

				{#if !isMasked && (isArchived || achTags.length > 0)}
					<div class="card-tags">
						{#if isArchived}
							<span class="micro-tag">{$i18n.t('game.archived')}</span>
						{/if}
						{#each achTags as tag (tag)}
							<span class="micro-tag">{tagLabels?.[tag] ?? tag}</span>
						{/each}
					</div>
				{/if}

				{#if hasProgress && ach.max_progress}
					<div class="card-progress">
						<div class="card-progress-track">
							<div class="card-progress-fill" style:width="{progressPct}%"></div>
						</div>
						<span class="card-progress-val tabular-nums">
							{formatProgressVal(progressCur)} / {formatProgressVal(ach.max_progress)}
						</span>
					</div>
				{/if}

				{#if !isMasked && noteText && onOpenMetaEditor}
					<button
						type="button"
						class="card-note"
						title={$i18n.t('game.note.edit')}
						onclick={() => onOpenMetaEditor?.(ach)}
					>
						{noteText}
					</button>
				{/if}
			</div>

			<div class="card-right">
				{#if hasRarityPct}
					<span class="rarity-metric tabular-nums" title={rarityTooltip}>
						<span class="rarity-dot" style:background={rarityColor} aria-hidden="true"></span>
						<span>{pctNum.toFixed(1)}%</span>
					</span>
				{/if}
				{#if isUnlocked && ach.unlocked_time}
					<span class="card-date tabular-nums">{formatDate(ach.unlocked_time)}</span>
				{/if}
			</div>

			{#if showCardActions}
				<div class="card-actions" data-row-menu-container>
					{#if onTogglePin}
						<button
							type="button"
							class="icon-btn"
							class:is-active={pinned}
							aria-pressed={pinned}
							aria-label={pinned ? $i18n.t('hud.unpin') : $i18n.t('hud.pin')}
							title={pinned ? $i18n.t('hud.unpin') : $i18n.t('hud.pin')}
							onclick={() => onTogglePin?.(ach.key)}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill={pinned ? 'currentColor' : 'none'}
								stroke="currentColor"
								stroke-width="2"
								aria-hidden="true"
							>
								<line x1="12" y1="17" x2="12" y2="22" />
								<path
									d="M5 17h14v-1.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V6h1a2 2 0 0 0 0-4H8a2 2 0 0 0 0 4h1v4.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24Z"
								/>
							</svg>
						</button>
					{/if}

					{#if !isMasked && onOpenMetaEditor}
						<button
							type="button"
							class="icon-btn"
							class:is-active={editingMeta || Boolean(noteText) || achTags.length > 0}
							aria-label={$i18n.t('game.note.edit')}
							title={$i18n.t('game.note.edit')}
							onclick={() => onOpenMetaEditor?.(ach)}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 16 16"
								fill="none"
								stroke="currentColor"
								stroke-width="1.6"
								aria-hidden="true"
							>
								<path
									d="M10.5 2.5H4a1.5 1.5 0 0 0-1.5 1.5v8A1.5 1.5 0 0 0 4 13.5h8a1.5 1.5 0 0 0 1.5-1.5V5.5Z"
								/>
								<path d="M10 2.5V6h3.5" />
								<path d="M5.5 8.5h5M5.5 11h3.5" />
							</svg>
						</button>
					{/if}

					{#if onToggleMenu}
						<button
							type="button"
							class="icon-btn"
							class:is-active={menuOpen}
							aria-haspopup="menu"
							aria-expanded={menuOpen}
							aria-label={$i18n.t('game.editAchievementDate')}
							onclick={(e) => {
								e.stopPropagation();
								onToggleMenu?.(ach.key);
							}}
						>
							<svg
								width="13"
								height="13"
								viewBox="0 0 24 24"
								fill="currentColor"
								aria-hidden="true"
							>
								<circle cx="5" cy="12" r="1.8" />
								<circle cx="12" cy="12" r="1.8" />
								<circle cx="19" cy="12" r="1.8" />
							</svg>
						</button>
					{/if}

					{#if menuOpen}
						<div class="row-menu" role="menu">
							{#if onOpenAchEditor}
								<button
									type="button"
									role="menuitem"
									class="row-menu-item"
									onclick={() => {
										onOpenAchEditor?.(ach);
										onCloseMenu?.();
									}}
								>
									<span>{$i18n.t('game.edit')}</span>
								</button>
							{/if}

							{#if !isMasked}
								{#if onCopyName}
									<button
										type="button"
										role="menuitem"
										class="row-menu-item"
										onclick={() => onCopyName?.(ach.name || ach.key, ach.key)}
									>
										<span>{copied ? $i18n.t('game.copied') : $i18n.t('game.copyName')}</span>
									</button>
								{/if}
								{#if onFindGuide}
									<button
										type="button"
										role="menuitem"
										class="row-menu-item"
										onclick={() => {
											onFindGuide?.(ach.name || ach.key);
											onCloseMenu?.();
										}}
									>
										<span>{$i18n.t('game.findGuide')}</span>
									</button>
								{/if}
								{#if onToggleTag && tagLabels}
									<div class="row-menu-sep" role="separator"></div>
									{#each ACHIEVEMENT_TAG_KEYS as tagKey (tagKey)}
										{@const active = achTags.includes(tagKey)}
										<button
											type="button"
											role="menuitemcheckbox"
											aria-checked={active}
											class="row-menu-item"
											class:is-checked={active}
											onclick={() => onToggleTag?.(ach, tagKey)}
										>
											<span>{tagLabels[tagKey]}</span>
											{#if active}
												<svg
													width="12"
													height="12"
													viewBox="0 0 24 24"
													fill="none"
													stroke="currentColor"
													stroke-width="2.5"
													aria-hidden="true"
												>
													<polyline points="20 6 9 17 4 12" />
												</svg>
											{/if}
										</button>
									{/each}
								{/if}
								{#if noteText && onClearNote}
									<div class="row-menu-sep" role="separator"></div>
									<button
										type="button"
										role="menuitem"
										class="row-menu-item is-danger"
										onclick={() => {
											onClearNote?.(ach.key);
											onCloseMenu?.();
										}}
									>
										<span>{$i18n.t('game.note.clear')}</span>
									</button>
								{/if}
							{/if}
						</div>
					{/if}
				</div>
			{/if}
		</div>

		{#if editingAch && onSaveAchEdit && onCloseAchEditor}
			<div class="inline-editor">
				<div class="editor-left">
					<button
						type="button"
						class="state-toggle"
						class:active={editAchUnlocked}
						aria-pressed={editAchUnlocked}
						onclick={() => (editAchUnlocked = !editAchUnlocked)}
					>
						{editAchUnlocked ? $i18n.t('game.stateUnlocked') : $i18n.t('game.stateLocked')}
					</button>
					{#if editAchUnlocked}
						<input
							type="datetime-local"
							class="editor-input tabular-nums"
							aria-label={$i18n.t('game.dateTimeLabel')}
							bind:value={editAchDateTime}
						/>
						<button
							type="button"
							class="editor-btn"
							onclick={() =>
								(editAchDateTime = unixToLocalDatetimeInput(Math.floor(Date.now() / 1000)))}
						>
							{$i18n.t('game.now')}
						</button>
					{/if}
				</div>
				<div class="editor-right">
					<button
						type="button"
						class="editor-btn is-primary"
						disabled={savingAchEdit}
						onclick={() => onSaveAchEdit?.(ach.key, editAchUnlocked, editAchDateTime)}
					>
						{savingAchEdit ? '...' : $i18n.t('game.save')}
					</button>
					<button type="button" class="editor-btn" onclick={() => onCloseAchEditor?.()}>
						{$i18n.t('game.cancel')}
					</button>
				</div>
			</div>
		{/if}

		{#if !isMasked && editingMeta && onSaveNote && onCloseMetaEditor && onToggleTag && tagLabels}
			<div class="inline-editor meta-editor">
				<div class="tag-toggles">
					{#each ACHIEVEMENT_TAG_KEYS as tagKey (tagKey)}
						{@const active = achTags.includes(tagKey)}
						<button
							type="button"
							class="tag-toggle"
							class:active
							aria-pressed={active}
							onclick={() => onToggleTag?.(ach, tagKey)}
						>
							{tagLabels[tagKey]}
						</button>
					{/each}
				</div>
				<div class="note-row">
					<input
						type="text"
						class="editor-input note-input"
						placeholder={$i18n.t('game.note.placeholder')}
						aria-label={$i18n.t('game.note.badgeTitle')}
						bind:value={editNoteText}
						onkeydown={(e) => {
							if (e.key === 'Enter') {
								e.preventDefault();
								onSaveNote?.(ach.key, editNoteText);
							} else if (e.key === 'Escape') {
								onCloseMetaEditor?.();
							}
						}}
					/>
					<button
						type="button"
						class="editor-btn is-primary"
						disabled={savingMetaNote}
						onclick={() => onSaveNote?.(ach.key, editNoteText)}
					>
						{savingMetaNote ? '...' : $i18n.t('game.note.save')}
					</button>
					{#if (noteText || editNoteText.trim()) && onClearNote}
						<button
							type="button"
							class="editor-btn is-danger"
							disabled={savingMetaNote}
							onclick={() => {
								editNoteText = '';
								onClearNote?.(ach.key);
							}}
						>
							{$i18n.t('game.note.clear')}
						</button>
					{/if}
					<button type="button" class="editor-btn" onclick={() => onCloseMetaEditor?.()}>
						{$i18n.t('game.note.cancel')}
					</button>
				</div>
			</div>
		{/if}
	</div>
{/if}

<style>
	/* ── Compact Variant (Home Activity Feed) ── */
	.ach-compact {
		width: 100%;
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 10px 8px;
		border: none;
		border-radius: 10px;
		background: transparent;
		text-align: left;
		cursor: pointer;
		color: inherit;
		transition: background 0.16s var(--ease-out);
	}

	.ach-compact:hover {
		background: var(--surface-hover);
	}

	.compact-icon {
		width: 36px;
		height: 36px;
		border-radius: 8px;
		overflow: hidden;
		background: var(--bg-surface-elevated);
		color: var(--text-muted);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.compact-icon img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.compact-info {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.compact-name {
		font-size: 13px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.compact-meta {
		font-size: 11.5px;
		color: var(--text-muted);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* ── Card Variant (Game Detail 2-column Grid) ── */
	.ach-card {
		position: relative;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: 14px;
		padding: 14px 16px;
		display: flex;
		flex-direction: column;
		gap: 12px;
		min-width: 0;
		transition:
			background 0.16s var(--ease-out),
			border-color 0.16s var(--ease-out);
	}

	.ach-card:not(.menu-open):not(.actions-active) {
		content-visibility: auto;
		contain-intrinsic-size: 0 78px;
	}

	.ach-card.menu-open {
		z-index: 40;
	}

	.ach-card:hover {
		background: var(--bg-surface-elevated);
		border-color: var(--border-hover);
	}

	.ach-card.highlighted {
		border-color: rgba(255, 255, 255, 0.32);
	}

	.ach-card.jump-flash {
		animation: kuroFlash 1.8s var(--ease-out);
	}

	@keyframes kuroFlash {
		0% {
			background: rgba(255, 255, 255, 0.14);
			border-color: rgba(255, 255, 255, 0.48);
		}
		100% {
			background: var(--bg-surface);
			border-color: var(--border-subtle);
		}
	}

	.ach-card-main {
		display: flex;
		align-items: center;
		gap: 14px;
		min-width: 0;
	}

	.card-icon {
		width: 44px;
		height: 44px;
		border-radius: 10px;
		overflow: hidden;
		background: var(--bg-floating-solid);
		color: var(--text-muted);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.card-icon img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.card-icon img.muted {
		opacity: 0.4;
		filter: grayscale(0.75);
	}

	.ach-card.is-archived:not(.is-unlocked) .card-icon {
		opacity: 0.55;
	}

	.card-body {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.card-title-row {
		display: flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
	}

	.card-name {
		font-size: 13.5px;
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.ach-card.is-locked .card-name {
		color: var(--text-secondary);
	}

	.card-name.is-masked {
		color: var(--text-muted);
	}

	.pin-mark {
		color: var(--text-primary);
		display: inline-flex;
		flex-shrink: 0;
	}

	.card-desc {
		font-size: 12px;
		color: var(--text-secondary);
		line-height: 1.4;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}

	.card-desc.is-masked {
		color: var(--text-muted);
		font-style: italic;
	}

	.card-tags {
		display: flex;
		flex-wrap: wrap;
		gap: 5px;
		margin-top: 2px;
	}

	.micro-tag {
		font-size: 10.5px;
		font-weight: 500;
		padding: 1px 7px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
	}

	.card-progress {
		display: flex;
		align-items: center;
		gap: 8px;
		margin-top: 4px;
	}

	.card-progress-track {
		flex: 1;
		max-width: 160px;
		height: 3px;
		border-radius: var(--radius-pill);
		background: var(--bg-floating-solid);
		overflow: hidden;
	}

	.card-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--text-primary);
	}

	.card-progress-val {
		font-size: 11px;
		color: var(--text-muted);
	}

	.card-note {
		margin-top: 3px;
		padding: 3px 8px;
		border-radius: 6px;
		border: none;
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
		font-size: 11.5px;
		text-align: left;
		width: fit-content;
		max-width: 100%;
		cursor: pointer;
	}

	.card-right {
		display: flex;
		flex-direction: column;
		align-items: flex-end;
		gap: 3px;
		flex-shrink: 0;
	}

	.rarity-metric {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.rarity-dot {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		flex-shrink: 0;
	}

	.card-date {
		font-size: 11px;
		color: var(--text-muted);
		white-space: nowrap;
	}

	.card-actions {
		position: relative;
		display: flex;
		align-items: center;
		gap: 2px;
		opacity: 0;
		pointer-events: none;
		margin-left: 2px;
		transition: opacity 0.14s var(--ease-out);
	}

	.ach-card:hover .card-actions,
	.ach-card:focus-within .card-actions,
	.ach-card.actions-active .card-actions {
		opacity: 1;
		pointer-events: auto;
	}

	.icon-btn {
		width: 26px;
		height: 26px;
		border-radius: 50%;
		border: none;
		background: transparent;
		color: var(--text-muted);
		display: flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		transition:
			background 0.14s var(--ease-out),
			color 0.14s var(--ease-out);
	}

	.icon-btn:hover,
	.icon-btn.is-active {
		background: var(--bg-floating-solid);
		color: var(--text-primary);
	}

	.row-menu {
		position: absolute;
		top: calc(100% + 6px);
		right: 0;
		min-width: 170px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-hover);
		border-radius: 12px;
		padding: 5px;
		display: flex;
		flex-direction: column;
		gap: 2px;
		box-shadow: var(--shadow-modal);
		z-index: 60;
	}

	.row-menu-item {
		width: 100%;
		padding: 7px 10px;
		border-radius: 8px;
		border: none;
		background: transparent;
		color: var(--text-secondary);
		font-size: 12px;
		font-weight: 500;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		text-align: left;
		cursor: pointer;
	}

	.row-menu-item:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.row-menu-item.is-checked {
		color: var(--text-primary);
	}

	.row-menu-item.is-danger:hover {
		color: var(--status-err);
	}

	.row-menu-sep {
		height: 1px;
		background: var(--border-subtle);
		margin: 4px 6px;
	}

	.inline-editor {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: 8px;
		padding-top: 10px;
		border-top: 1px solid var(--border-subtle);
	}

	.inline-editor.meta-editor {
		flex-direction: column;
		align-items: stretch;
	}

	.editor-left,
	.editor-right,
	.tag-toggles,
	.note-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: 6px;
	}

	.state-toggle,
	.tag-toggle {
		height: 28px;
		padding: 0 11px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating-solid);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
	}

	.state-toggle.active,
	.tag-toggle.active {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
		font-weight: 600;
	}

	.editor-input {
		height: 28px;
		padding: 0 10px;
		border-radius: 8px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-floating-solid);
		color: var(--text-primary);
		font-size: 12px;
		outline: none;
	}

	.note-input {
		flex: 1;
		min-width: 140px;
	}

	.editor-btn {
		height: 28px;
		padding: 0 12px;
		border-radius: var(--radius-pill);
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 600;
		cursor: pointer;
	}

	.editor-btn:hover {
		color: var(--text-primary);
		background: var(--surface-hover);
	}

	.editor-btn.is-primary {
		background: var(--active-bg);
		color: var(--active-text);
		border-color: transparent;
	}

	.editor-btn.is-danger {
		color: var(--status-err);
	}

	@media (max-width: 640px) {
		.card-actions {
			opacity: 1;
			pointer-events: auto;
		}
	}
</style>
