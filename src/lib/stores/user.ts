// src/lib/stores/user.ts
import { writable, get } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { settings } from './settings.js';

export interface SteamUser {
	steamid: string;
	personaname: string;
	avatarfull: string;
}

const STEAM_USER_CACHE_KEY = 'accolade:steam-user:v1';

function readCachedSteamUser(): SteamUser | null {
	if (typeof localStorage === 'undefined') return null;
	try {
		const raw = localStorage.getItem(STEAM_USER_CACHE_KEY);
		if (!raw) return null;
		const parsed = JSON.parse(raw) as Partial<SteamUser> | null;
		if (
			parsed &&
			typeof parsed.steamid === 'string' &&
			typeof parsed.personaname === 'string' &&
			typeof parsed.avatarfull === 'string'
		) {
			return {
				steamid: parsed.steamid,
				personaname: parsed.personaname,
				avatarfull: parsed.avatarfull
			};
		}
		return null;
	} catch {
		return null;
	}
}

function writeCachedSteamUser(user: SteamUser | null): void {
	if (typeof localStorage === 'undefined') return;
	try {
		if (user) {
			localStorage.setItem(STEAM_USER_CACHE_KEY, JSON.stringify(user));
		} else {
			localStorage.removeItem(STEAM_USER_CACHE_KEY);
		}
	} catch {
		// Ignore storage quota errors
	}
}

export const steamUser = writable<SteamUser | null>(readCachedSteamUser());

export async function refreshSteamUser() {
	const s = get(settings);
	if (!s.steamId || !s.steamApiKey) {
		steamUser.set(null);
		writeCachedSteamUser(null);
		return;
	}

	try {
		const user = await invoke<SteamUser | null>('get_steam_user', {
			apiKey: s.steamApiKey,
			steamId: s.steamId
		});
		steamUser.set(user);
		writeCachedSteamUser(user);
	} catch (err) {
		console.error('Failed to fetch steam user:', err);
		if (get(steamUser)?.steamid !== s.steamId) {
			steamUser.set(null);
			writeCachedSteamUser(null);
		}
	}
}
