// src/lib/stores/update.ts
import { writable } from 'svelte/store';
import type { Update } from '@tauri-apps/plugin-updater';

export type UpdateStatus =
	| 'idle'
	| 'checking'
	| 'up-to-date'
	| 'available'
	| 'downloading'
	| 'ready'
	| 'error';

export interface UpdateState {
	status: UpdateStatus;
	version: string | null;
	notes: string | null;
	progress: number | null;
	error: string | null;
	dismissed: boolean;
}

const initialState: UpdateState = {
	status: 'idle',
	version: null,
	notes: null,
	progress: null,
	error: null,
	dismissed: false
};

export const updateState = writable<UpdateState>(initialState);

let pendingUpdate: Update | null = null;
let checkInFlight: Promise<void> | null = null;
let installInFlight = false;

export async function checkForUpdates(silent = true): Promise<void> {
	if (checkInFlight) return checkInFlight;

	checkInFlight = (async () => {
		if (!silent) {
			updateState.update((s) => ({ ...s, status: 'checking', error: null, dismissed: false }));
		}

		try {
			const { check } = await import('@tauri-apps/plugin-updater');
			const update = await check();

			if (update) {
				pendingUpdate = update;
				updateState.set({
					status: 'available',
					version: update.version,
					notes: update.body ?? null,
					progress: null,
					error: null,
					dismissed: false
				});
			} else if (!silent) {
				pendingUpdate = null;
				updateState.set({
					status: 'up-to-date',
					version: null,
					notes: null,
					progress: null,
					error: null,
					dismissed: false
				});
			} else {
				updateState.update((s) => ({ ...s, status: 'idle' }));
			}
		} catch (err) {
			console.error('[update] check failed:', err);
			if (silent) {
				// A background check failing (offline, endpoint unreachable, dev environment, etc.)
				// should never interrupt the user with an error toast - only surface errors
				// when the user explicitly requested the check.
				updateState.update((s) => ({ ...s, status: 'idle' }));
			} else {
				updateState.update((s) => ({
					...s,
					status: 'error',
					error: err instanceof Error ? err.message : String(err),
					dismissed: false
				}));
			}
		} finally {
			checkInFlight = null;
		}
	})();

	return checkInFlight;
}

export async function installUpdate(): Promise<void> {
	if (!pendingUpdate || installInFlight) return;
	installInFlight = true;

	updateState.update((s) => ({
		...s,
		status: 'downloading',
		progress: null,
		error: null,
		dismissed: false
	}));

	let totalBytes = 0;
	let downloadedBytes = 0;

	try {
		await pendingUpdate.downloadAndInstall((event) => {
			switch (event.event) {
				case 'Started':
					totalBytes = event.data.contentLength ?? 0;
					downloadedBytes = 0;
					if (totalBytes > 0) {
						updateState.update((s) => ({ ...s, progress: 0 }));
					}
					break;
				case 'Progress':
					downloadedBytes += event.data.chunkLength;
					updateState.update((s) => ({
						...s,
						progress: totalBytes > 0 ? Math.min(100, (downloadedBytes / totalBytes) * 100) : null
					}));
					break;
				case 'Finished':
					updateState.update((s) => ({ ...s, progress: 100 }));
					break;
			}
		});

		updateState.update((s) => ({ ...s, status: 'ready', progress: 100 }));
		const { relaunch } = await import('@tauri-apps/plugin-process');
		await relaunch();
	} catch (err) {
		console.error('[update] install failed:', err);
		updateState.update((s) => ({
			...s,
			status: 'error',
			error: err instanceof Error ? err.message : String(err),
			dismissed: false
		}));
	} finally {
		installInFlight = false;
	}
}

export function dismissUpdate(): void {
	updateState.update((s) => ({ ...s, dismissed: true }));
}

export function reopenUpdateNotice(): void {
	updateState.update((s) => ({ ...s, dismissed: false }));
}

export async function retryUpdate(): Promise<void> {
	if (pendingUpdate) {
		return installUpdate();
	}
	return checkForUpdates(false);
}
