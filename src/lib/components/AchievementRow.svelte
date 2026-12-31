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
	import {
		formatShortDate,
		formatDateTime as formatDateTimeCached
	} from '$lib/utils/dateFormat.js';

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
		return formatShortDate(ts, $i18n.locale);
	}

	function formatDateTime(ts: number | null): string {
		return formatDateTimeCached(ts, $i18n.locale);
	}

	function attachTracker(node: HTMLElement) {
		if (!trackRow) return;
		return trackRow(node, ach.key);
	}
</script>

{#if variant === 'compact'}
	<button type="button" class="ach-compact" {onclick} use:attachTracker>
		<div
			class="compact-icon"
			class:has-rarity-glow={hasRarityPct}
			data-rarity={hasRarityPct ? rarityTier : undefined}
			style:--rarity-color={hasRarityPct ? rarityColor : undefined}
		>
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
			<div
				class="card-icon"
				class:has-rarity-glow={!isMasked && hasRarityPct}
				data-rarity={!isMasked && hasRarityPct ? rarityTier : undefined}
				style:--rarity-color={!isMasked && hasRarityPct ? rarityColor : undefined}
			>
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
						<span class="pin-mark" aria-label={$i18n.t('hud.pin')} title={$i18n.t('hud.pin')}>
							<svg
								width="12"
								height="12"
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
		transition:
			background var(--dur-fast, 160ms) var(--ease-out),
			transform var(--dur-fast, 160ms) var(--ease-out);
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
		border: 1px solid transparent;
		color: var(--text-muted);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		transition:
			transform var(--dur-fast, 160ms) var(--ease-out),
			box-shadow var(--dur-med, 220ms) var(--ease-out),
			border-color var(--dur-med, 220ms) var(--ease-out);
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
			background var(--dur-fast, 160ms) var(--ease-out),
			border-color var(--dur-fast, 160ms) var(--ease-out),
			transform var(--dur-fast, 160ms) var(--ease-out);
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
		transform: translateY(-1px);
	}

	.ach-card.menu-open:hover {
		transform: none;
	}

	.ach-card.highlighted {
		border-color: var(--accent-border, rgba(255, 255, 255, 0.32));
	}

	.ach-card.jump-flash {
		animation: achRowFlash 1.8s var(--ease-out);
	}

	@keyframes achRowFlash {
		0% {
			background: var(--accent-soft, rgba(255, 255, 255, 0.14));
			border-color: var(--accent-border, rgba(255, 255, 255, 0.48));
		}
		100% {
			background: var(--bg-surface);
			border-color: var(--border-subtle);
		}
	}

	@keyframes menuIn {
		from {
			opacity: 0;
			transform: translateY(-6px) scale(0.96);
		}
		to {
			opacity: 1;
			transform: none;
		}
	}

	@keyframes drawerIn {
		from {
			opacity: 0;
			transform: translateY(-6px) scale(0.985);
		}
		to {
			opacity: 1;
			transform: none;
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
		border: 1px solid transparent;
		color: var(--text-muted);
		flex-shrink: 0;
		display: flex;
		align-items: center;
		justify-content: center;
		transition:
			transform var(--dur-fast, 160ms) var(--ease-out),
			box-shadow var(--dur-med, 220ms) var(--ease-out),
			border-color var(--dur-med, 220ms) var(--ease-out);
	}

	.card-icon img {
		width: 100%;
		height: 100%;
		object-fit: cover;
		display: block;
	}

	.card-icon img.muted {
		opacity: 0.52;
		filter: grayscale(0.68);
	}

	:global([data-theme='light']) .card-icon img.muted {
		opacity: 0.65;
		filter: grayscale(0.58);
	}

	.ach-card.is-archived:not(.is-unlocked) .card-icon {
		opacity: 0.55;
	}

	/* ── Light, Visible Rarity Glow ── */
	.card-icon.has-rarity-glow,
	.compact-icon.has-rarity-glow {
		border: 1px solid color-mix(in srgb, var(--rarity-color) 48%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 34%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.card-icon.has-rarity-glow[data-rarity='common'],
	.compact-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 26%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.card-icon.has-rarity-glow[data-rarity='epic'],
	.card-icon.has-rarity-glow[data-rarity='legendary'],
	.card-icon.has-rarity-glow[data-rarity='mythic'],
	.compact-icon.has-rarity-glow[data-rarity='epic'],
	.compact-icon.has-rarity-glow[data-rarity='legendary'],
	.compact-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 62%, transparent);
		box-shadow:
			0 0 15px color-mix(in srgb, var(--rarity-color) 42%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 28%, transparent);
	}

	.ach-card.is-locked .card-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 22%, transparent);
		box-shadow:
			0 0 10px color-mix(in srgb, var(--rarity-color) 15%, transparent),
			0 0 3px color-mix(in srgb, var(--rarity-color) 11%, transparent);
	}

	.ach-card.is-locked .card-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 12%, transparent);
		box-shadow: 0 0 8px color-mix(in srgb, var(--rarity-color) 7%, transparent);
	}

	.ach-card.is-locked .card-icon.has-rarity-glow[data-rarity='epic'],
	.ach-card.is-locked .card-icon.has-rarity-glow[data-rarity='legendary'],
	.ach-card.is-locked .card-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 28%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 19%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 13%, transparent);
	}

	.ach-card:hover .card-icon,
	.ach-compact:hover .compact-icon {
		transform: scale(1.04);
	}

	.ach-card:hover .card-icon.has-rarity-glow,
	.ach-compact:hover .compact-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 64%, transparent);
		box-shadow:
			0 0 16px color-mix(in srgb, var(--rarity-color) 44%, transparent),
			0 0 6px color-mix(in srgb, var(--rarity-color) 32%, transparent);
	}

	.ach-card:hover .card-icon.has-rarity-glow[data-rarity='common'],
	.ach-compact:hover .compact-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 36%, transparent);
		box-shadow: 0 0 12px color-mix(in srgb, var(--rarity-color) 24%, transparent);
	}

	.ach-card:hover .card-icon.has-rarity-glow[data-rarity='epic'],
	.ach-card:hover .card-icon.has-rarity-glow[data-rarity='legendary'],
	.ach-card:hover .card-icon.has-rarity-glow[data-rarity='mythic'],
	.ach-compact:hover .compact-icon.has-rarity-glow[data-rarity='epic'],
	.ach-compact:hover .compact-icon.has-rarity-glow[data-rarity='legendary'],
	.ach-compact:hover .compact-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 76%, transparent);
		box-shadow:
			0 0 20px color-mix(in srgb, var(--rarity-color) 52%, transparent),
			0 0 7px color-mix(in srgb, var(--rarity-color) 36%, transparent);
	}

	.ach-card.is-locked:hover .card-icon.has-rarity-glow {
		border-color: color-mix(in srgb, var(--rarity-color) 36%, transparent);
		box-shadow:
			0 0 12px color-mix(in srgb, var(--rarity-color) 24%, transparent),
			0 0 4px color-mix(in srgb, var(--rarity-color) 16%, transparent);
	}

	.ach-card.is-locked:hover .card-icon.has-rarity-glow[data-rarity='common'] {
		border-color: color-mix(in srgb, var(--rarity-color) 20%, transparent);
		box-shadow: 0 0 10px color-mix(in srgb, var(--rarity-color) 12%, transparent);
	}

	.ach-card.is-locked:hover .card-icon.has-rarity-glow[data-rarity='epic'],
	.ach-card.is-locked:hover .card-icon.has-rarity-glow[data-rarity='legendary'],
	.ach-card.is-locked:hover .card-icon.has-rarity-glow[data-rarity='mythic'] {
		border-color: color-mix(in srgb, var(--rarity-color) 44%, transparent);
		box-shadow:
			0 0 15px color-mix(in srgb, var(--rarity-color) 30%, transparent),
			0 0 5px color-mix(in srgb, var(--rarity-color) 20%, transparent);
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
		color: var(--accent);
		display: inline-flex;
		align-items: center;
		justify-content: center;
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
		display: inline-flex;
		align-items: center;
		height: 20px;
		padding: 0 8px;
		font-size: 10.5px;
		font-weight: 500;
		line-height: 1;
		white-space: nowrap;
		border-radius: var(--radius-pill);
		background: var(--bg-base);
		border: 1px solid var(--border-subtle);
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
		min-width: 48px;
		max-width: 168px;
		height: 4px;
		border-radius: var(--radius-pill);
		background: color-mix(in srgb, var(--text-primary) 12%, transparent);
		overflow: hidden;
	}

	.card-progress-fill {
		height: 100%;
		border-radius: var(--radius-pill);
		background: var(--accent);
		transition: width var(--dur-slow, 350ms) var(--ease-out);
	}

	.card-progress-val {
		font-size: 11px;
		font-weight: 500;
		color: var(--text-secondary);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.card-note {
		margin-top: 3px;
		padding: 3px 8px;
		border-radius: 6px;
		border: 1px solid var(--border-subtle);
		background: var(--bg-base);
		color: var(--text-secondary);
		font-size: 11.5px;
		text-align: left;
		width: fit-content;
		max-width: 100%;
		overflow-wrap: anywhere;
		cursor: pointer;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			border-color var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out);
	}

	.card-note:hover {
		background: var(--surface-hover);
		border-color: var(--border-hover);
		color: var(--text-primary);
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
		transition: opacity var(--dur-fast, 140ms) var(--ease-out);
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
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out),
			transform var(--dur-fast, 140ms) var(--ease-out);
	}

	.icon-btn:hover {
		background: var(--bg-base);
		color: var(--text-primary);
	}

	.icon-btn.is-active {
		background: var(--accent-soft, var(--bg-floating-solid));
		color: var(--accent);
	}

	.row-menu {
		position: absolute;
		top: calc(100% + 6px);
		right: 0;
		min-width: 170px;
		max-width: calc(100vw - 32px);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-hover);
		border-radius: 12px;
		padding: 5px;
		display: flex;
		flex-direction: column;
		gap: 2px;
		box-shadow: var(--shadow-modal);
		z-index: 60;
		transform-origin: top right;
		animation: menuIn var(--dur-fast, 160ms) var(--ease-out);
	}

	:global([data-theme='light']) .row-menu {
		background: var(--bg-surface);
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
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out);
	}

	.row-menu-item:hover {
		background: var(--surface-hover);
		color: var(--text-primary);
	}

	.row-menu-item.is-checked {
		background: var(--accent-soft);
		color: var(--accent);
		font-weight: 600;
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
		animation: drawerIn var(--dur-med, 220ms) var(--ease-out);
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
		background: var(--bg-base);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			border-color var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out);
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
		background: var(--bg-base);
		color: var(--text-primary);
		font-size: 12px;
		outline: none;
		transition: border-color var(--dur-fast, 140ms) var(--ease-out);
	}

	.editor-input:focus {
		border-color: var(--accent-border, var(--border-hover));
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
		transition:
			background var(--dur-fast, 140ms) var(--ease-out),
			color var(--dur-fast, 140ms) var(--ease-out),
			border-color var(--dur-fast, 140ms) var(--ease-out);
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

	@media (max-width: 520px) {
		.ach-card-main {
			flex-wrap: wrap;
		}

		.card-actions {
			width: 100%;
			justify-content: flex-end;
			margin-left: 0;
			padding-top: 6px;
			border-top: 1px solid var(--border-subtle);
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.ach-card,
		.ach-compact,
		.card-icon,
		.compact-icon,
		.card-progress-fill,
		.card-actions,
		.card-note,
		.icon-btn,
		.row-menu-item,
		.state-toggle,
		.tag-toggle,
		.editor-input,
		.editor-btn {
			transition: none;
		}

		.ach-card:hover,
		.ach-card:hover .card-icon,
		.ach-compact:hover .compact-icon {
			transform: none;
		}

		.ach-card.jump-flash,
		.row-menu,
		.inline-editor {
			animation: none;
		}
	}
</style>
