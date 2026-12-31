import { derived, get, writable } from 'svelte/store';
import { settings } from './settings.js';
import { fr } from './locales/fr.js';

export const languages = ['fr', 'en', 'es', 'de', 'it'] as const;
export type LanguageCode = (typeof languages)[number];

const localeByLanguage: Record<LanguageCode, string> = {
	fr: 'fr-FR',
	en: 'en-US',
	es: 'es-ES',
	de: 'de-DE',
	it: 'it-IT'
};

export type TranslationKey = keyof typeof fr;
type TranslationParams = Record<string, string | number>;
type TranslationDict = Partial<Record<TranslationKey, string>>;

const loadedLocales: Partial<Record<LanguageCode, TranslationDict>> = {
	fr
};

const localeLoaders: Record<Exclude<LanguageCode, 'fr'>, () => Promise<TranslationDict>> = {
	en: () => import('./locales/en.js').then((m) => m.en),
	es: () => import('./locales/es.js').then((m) => m.es),
	de: () => import('./locales/de.js').then((m) => m.de),
	it: () => import('./locales/it.js').then((m) => m.it)
};

const loadingLocales = new Map<LanguageCode, Promise<void>>();
const localeVersion = writable(0);

function normalizeLanguage(input: string): LanguageCode {
	return (languages as readonly string[]).includes(input) ? (input as LanguageCode) : 'fr';
}

export function ensureLocaleLoaded(language: LanguageCode): Promise<void> {
	const normalized = normalizeLanguage(language);
	if (normalized === 'fr' || loadedLocales[normalized]) return Promise.resolve();

	const inFlight = loadingLocales.get(normalized);
	if (inFlight) return inFlight;

	const promise = localeLoaders[normalized]()
		.then((dict) => {
			loadedLocales[normalized] = dict;
			localeVersion.update((v) => v + 1);
		})
		.catch((err) => {
			console.error(`[i18n] Failed to load locale "${normalized}":`, err);
		})
		.finally(() => {
			loadingLocales.delete(normalized);
		});

	loadingLocales.set(normalized, promise);
	return promise;
}

if (typeof window !== 'undefined') {
	const initialLang = normalizeLanguage(get(settings).language);
	if (initialLang !== 'fr') {
		void ensureLocaleLoaded(initialLang);
	}
	settings.subscribe(($settings) => {
		const lang = normalizeLanguage($settings.language);
		if (lang !== 'fr' && !loadedLocales[lang]) {
			void ensureLocaleLoaded(lang);
		}
	});
}

function interpolate(template: string, params?: TranslationParams): string {
	if (!params) return template;
	return template.replace(/\{(\w+)\}/g, (_, key: string) => String(params[key] ?? `{${key}}`));
}

export function translate(
	language: LanguageCode,
	key: TranslationKey,
	params?: TranslationParams
): string {
	const dict = loadedLocales[language];
	const localized = dict?.[key] ?? fr[key];
	return interpolate(localized, params);
}

export const languageOptions = [
	{ value: 'fr', label: 'Français' },
	{ value: 'en', label: 'English' },
	{ value: 'es', label: 'Español' },
	{ value: 'de', label: 'Deutsch' },
	{ value: 'it', label: 'Italiano' }
] as const;

export const i18n = derived([settings, localeVersion], ([$settings, $version]) => {
	void $version;
	const language = normalizeLanguage($settings.language);
	const locale = localeByLanguage[language];

	return {
		language,
		locale,
		t: (key: TranslationKey, params?: TranslationParams) => translate(language, key, params)
	};
});

const rarityByLanguage: Record<LanguageCode, string[]> = {
	fr: ['Mythique', 'Légendaire', 'Épique', 'Très rare', 'Rare', 'Peu commun', 'Commun'],
	en: ['Mythic', 'Legendary', 'Epic', 'Very rare', 'Rare', 'Uncommon', 'Common'],
	es: ['Mítico', 'Legendario', 'Épico', 'Muy raro', 'Raro', 'Poco común', 'Común'],
	de: ['Mythisch', 'Legendär', 'Episch', 'Sehr selten', 'Selten', 'Ungewöhnlich', 'Gewöhnlich'],
	it: ['Mitico', 'Leggendario', 'Epico', 'Molto raro', 'Raro', 'Non comune', 'Comune']
};

export function rarityLabelByIndex(language: LanguageCode, index: number): string {
	const list = rarityByLanguage[language] ?? rarityByLanguage.fr;
	return list[index] ?? list[list.length - 1];
}
