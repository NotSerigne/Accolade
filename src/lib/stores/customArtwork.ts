// src/lib/stores/customArtwork.ts
import { writable } from 'svelte/store';
import type { Game } from './Games.js';

export interface CustomGameArtwork {
	coverUrl?: string;
	heroUrl?: string;
	logoUrl?: string;
}

const STORAGE_KEY = 'accolade:custom-artwork:v1';

function readInitialArtwork(): Record<string, CustomGameArtwork> {
	if (typeof localStorage === 'undefined') return {};
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (!raw) return {};
		const parsed = JSON.parse(raw);
		return parsed && typeof parsed === 'object'
			? (parsed as Record<string, CustomGameArtwork>)
			: {};
	} catch {
		return {};
	}
}

function persistArtwork(map: Record<string, CustomGameArtwork>): void {
	if (typeof localStorage === 'undefined') return;
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(map));
	} catch {
		// Ignore quota errors
	}
}

export const customArtwork = writable<Record<string, CustomGameArtwork>>(readInitialArtwork());

export function setGameArtwork(gameId: string, patch: CustomGameArtwork): void {
	if (!gameId) return;
	customArtwork.update((current) => {
		const prev = current[gameId] ?? {};
		const nextEntry: CustomGameArtwork = {
			coverUrl: patch.coverUrl !== undefined ? patch.coverUrl.trim() || undefined : prev.coverUrl,
			heroUrl: patch.heroUrl !== undefined ? patch.heroUrl.trim() || undefined : prev.heroUrl,
			logoUrl: patch.logoUrl !== undefined ? patch.logoUrl.trim() || undefined : prev.logoUrl
		};
		const next = { ...current };
		if (!nextEntry.coverUrl && !nextEntry.heroUrl && !nextEntry.logoUrl) {
			delete next[gameId];
		} else {
			next[gameId] = nextEntry;
		}
		persistArtwork(next);
		return next;
	});
}

export function resetGameArtwork(gameId: string): void {
	if (!gameId) return;
	customArtwork.update((current) => {
		if (!(gameId in current)) return current;
		const next = { ...current };
		delete next[gameId];
		persistArtwork(next);
		return next;
	});
}

function dedupe(candidates: Array<string | null | undefined>): string[] {
	const seen = new Set<string>();
	const result: string[] = [];
	for (const raw of candidates) {
		const url = raw?.trim();
		if (!url || seen.has(url)) continue;
		seen.add(url);
		result.push(url);
	}
	return result;
}

export function getGameCoverCandidates(game: Game, custom?: CustomGameArtwork | null): string[] {
	const sid = game.steam_id;
	return dedupe([
		custom?.coverUrl,
		sid
			? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${sid}/library_600x900_2x.jpg`
			: null,
		sid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${sid}/library_600x900.jpg` : null,
		game.steamgrid_icon_url,
		game.header_image_url,
		sid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${sid}/header.jpg` : null
	]);
}

export function getGameHeroCandidates(game: Game, custom?: CustomGameArtwork | null): string[] {
	const sid = game.steam_id;
	return dedupe([
		custom?.heroUrl,
		sid
			? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${sid}/library_hero.jpg`
			: null,
		sid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${sid}/library_hero.jpg` : null,
		game.background_image_url,
		game.header_image_url,
		sid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${sid}/header.jpg` : null
	]);
}

export function getGameLogoCandidates(game: Game, custom?: CustomGameArtwork | null): string[] {
	const sid = game.steam_id;
	return dedupe([
		custom?.logoUrl,
		sid
			? `https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/${sid}/logo.png`
			: null,
		sid ? `https://cdn.cloudflare.steamstatic.com/steam/apps/${sid}/logo.png` : null
	]);
}

export function getGamePlatformLabel(game: Game): string {
	if (typeof game.source === 'object' && game.source) {
		if (game.source.type === 'Emulator') {
			return game.source.value || 'PC';
		}
		return game.source.type;
	}
	return 'PC';
}

export function getUserInitials(name?: string | null): string {
	const trimmed = (name ?? '').trim();
	if (!trimmed) return 'AC';
	const words = trimmed.split(/\s+/).filter(Boolean);
	if (words.length >= 2) {
		return `${words[0][0]}${words[1][0]}`.toUpperCase();
	}
	const caps = trimmed.match(/[A-Z]/g);
	if (caps && caps.length >= 2) {
		return `${caps[0]}${caps[1]}`.toUpperCase();
	}
	return trimmed.slice(0, 2).toUpperCase();
}

const failedArtworkUrls = new Set<string>();

export function markArtworkUrlFailed(url: string): void {
	const trimmed = url?.trim();
	if (trimmed) {
		failedArtworkUrls.add(trimmed);
	}
}

export function isArtworkUrlFailed(url: string): boolean {
	const trimmed = url?.trim();
	return trimmed ? failedArtworkUrls.has(trimmed) : false;
}

export function filterAvailableUrls(urls: string[]): string[] {
	if (failedArtworkUrls.size === 0) return urls;
	return urls.filter((url) => {
		const trimmed = url?.trim();
		return Boolean(trimmed) && !failedArtworkUrls.has(trimmed);
	});
}
