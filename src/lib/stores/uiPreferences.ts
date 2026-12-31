import { writable } from 'svelte/store';

export type LibraryFilterTab = 'all' | 'favorites' | 'completed' | 'in-progress' | 'collections';

export const UNCATEGORIZED_COLLECTION = '__uncategorized__';

const VALID_TABS: readonly LibraryFilterTab[] = [
	'all',
	'favorites',
	'completed',
	'in-progress',
	'collections'
];

export interface GameFilters {
	status: 'all' | 'todo' | 'in-progress' | 'completed';
	favorite: 'all' | 'yes' | 'no';
	collection: string; // 'all', UNCATEGORIZED_COLLECTION, or tag name
	libraryTab: LibraryFilterTab;
	sortBy: 'name' | 'date' | 'completion' | 'exe_name' | 'remaining_time';
	sortOrder: 'asc' | 'desc';
	searchQuery: string;
	displayMode: 'grid' | 'list' | 'timeline';
}

const DEFAULT_FILTERS: GameFilters = {
	status: 'all',
	favorite: 'all',
	collection: 'all',
	libraryTab: 'all',
	sortBy: 'date',
	sortOrder: 'desc',
	searchQuery: '',
	displayMode: 'grid'
};

function inferTabFromLegacy(raw: Partial<GameFilters>): LibraryFilterTab {
	if (raw.libraryTab && (VALID_TABS as readonly string[]).includes(raw.libraryTab)) {
		return raw.libraryTab;
	}
	if (raw.favorite === 'yes') return 'favorites';
	if (raw.status === 'completed') return 'completed';
	if (raw.status === 'in-progress') return 'in-progress';
	if (raw.collection && raw.collection !== 'all') return 'collections';
	return 'all';
}

function normalizeFilters(raw: Partial<GameFilters>): GameFilters {
	const merged: GameFilters = {
		...DEFAULT_FILTERS,
		...raw
	};
	const libraryTab = inferTabFromLegacy(raw);
	const sortBy = merged.sortBy === 'exe_name' ? 'name' : merged.sortBy;
	const displayMode = merged.displayMode === 'list' ? 'list' : 'grid';

	return {
		...merged,
		libraryTab,
		sortBy,
		displayMode
	};
}

function createPersistentFilters() {
	const storageKey = 'accolade_game_filters';
	let initialValue = DEFAULT_FILTERS;

	if (typeof localStorage !== 'undefined') {
		const saved = localStorage.getItem(storageKey);
		if (saved) {
			try {
				const parsed = JSON.parse(saved) as Partial<GameFilters>;
				if (parsed && typeof parsed === 'object') {
					initialValue = normalizeFilters(parsed);
				}
			} catch (e) {
				console.error('Failed to parse saved filters', e);
			}
		}
	}

	const { subscribe, set, update } = writable<GameFilters>(initialValue);

	let persistTimer: ReturnType<typeof setTimeout> | null = null;
	let pendingValue: GameFilters | null = null;

	function flushPersist() {
		if (persistTimer !== null) {
			clearTimeout(persistTimer);
			persistTimer = null;
		}
		if (pendingValue !== null && typeof localStorage !== 'undefined') {
			try {
				localStorage.setItem(storageKey, JSON.stringify(pendingValue));
			} catch {
				// Ignore storage quota errors
			}
		}
		pendingValue = null;
	}

	let flushRegistered = false;

	function persist(value: GameFilters) {
		if (typeof localStorage === 'undefined') return;
		if (!flushRegistered && typeof window !== 'undefined') {
			flushRegistered = true;
			window.addEventListener('pagehide', flushPersist);
		}
		pendingValue = value;
		if (persistTimer !== null) {
			clearTimeout(persistTimer);
		}
		persistTimer = setTimeout(flushPersist, 150);
	}

	return {
		subscribe,
		set: (value: GameFilters) => {
			persist(value);
			set(value);
		},
		update: (fn: (v: GameFilters) => GameFilters) => {
			update((v) => {
				const next = fn(v);
				persist(next);
				return next;
			});
		},
		setTab: (tab: LibraryFilterTab) => {
			update((v) => {
				const next: GameFilters = {
					...v,
					libraryTab: tab,
					status: tab === 'completed' ? 'completed' : tab === 'in-progress' ? 'in-progress' : 'all',
					favorite: tab === 'favorites' ? 'yes' : 'all',
					collection: tab === 'collections' ? v.collection : 'all'
				};
				persist(next);
				return next;
			});
		},
		reset: () => {
			if (persistTimer !== null) {
				clearTimeout(persistTimer);
				persistTimer = null;
			}
			pendingValue = null;
			if (typeof localStorage !== 'undefined') {
				localStorage.removeItem(storageKey);
			}
			set(DEFAULT_FILTERS);
		}
	};
}

export const gameFilters = createPersistentFilters();
