// src/lib/utils/dateFormat.ts

const shortDateFormatters = new Map<string, Intl.DateTimeFormat>();
const mediumDateFormatters = new Map<string, Intl.DateTimeFormat>();
const dateTimeFormatters = new Map<string, Intl.DateTimeFormat>();
const mediumDateTimeFormatters = new Map<string, Intl.DateTimeFormat>();
const timeFormatters = new Map<string, Intl.DateTimeFormat>();
const weekdayDateFormatters = new Map<string, Intl.DateTimeFormat>();

function getFormatter(
	cache: Map<string, Intl.DateTimeFormat>,
	locale: string,
	options: Intl.DateTimeFormatOptions
): Intl.DateTimeFormat {
	const key = locale || 'default';
	let fmt = cache.get(key);
	if (!fmt) {
		fmt = new Intl.DateTimeFormat(locale || undefined, options);
		cache.set(key, fmt);
	}
	return fmt;
}

function toValidDateFromSeconds(ts: number | null | undefined): Date | null {
	if (!ts || !Number.isFinite(ts)) return null;
	const date = new Date(ts * 1000);
	return Number.isNaN(date.getTime()) ? null : date;
}

/** Formats a Unix timestamp (seconds) as a short locale date (`dd/mm/yy`), or `''` if falsy. */
export function formatShortDate(ts: number | null | undefined, locale: string): string {
	const date = toValidDateFromSeconds(ts);
	if (!date) return '';
	return getFormatter(shortDateFormatters, locale, {
		day: '2-digit',
		month: '2-digit',
		year: '2-digit'
	}).format(date);
}

/** Formats a Unix timestamp (seconds) as a medium locale date (`d MMM yyyy`), or `'—'` if falsy. */
export function formatMediumDate(ts: number | null | undefined, locale: string): string {
	const date = toValidDateFromSeconds(ts);
	if (!date) return '—';
	return getFormatter(mediumDateFormatters, locale, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	}).format(date);
}

/** Formats a Unix timestamp (seconds) as a numeric date and time (`dd/mm/yyyy HH:mm`), or `''` if falsy. */
export function formatDateTime(ts: number | null | undefined, locale: string): string {
	const date = toValidDateFromSeconds(ts);
	if (!date) return '';
	return getFormatter(dateTimeFormatters, locale, {
		day: '2-digit',
		month: '2-digit',
		year: 'numeric',
		hour: '2-digit',
		minute: '2-digit'
	}).format(date);
}

/** Formats a Unix timestamp (seconds) with `dateStyle: 'medium'` and `timeStyle: 'short'`, or `''` if falsy. */
export function formatMediumDateTime(ts: number | null | undefined, locale: string): string {
	const date = toValidDateFromSeconds(ts);
	if (!date) return '';
	return getFormatter(mediumDateTimeFormatters, locale, {
		dateStyle: 'medium',
		timeStyle: 'short'
	}).format(date);
}

/** Formats a `Date` as hour and minute (`HH:mm`). */
export function formatTime(date: Date, locale: string): string {
	if (!(date instanceof Date) || Number.isNaN(date.getTime())) return '';
	return getFormatter(timeFormatters, locale, {
		hour: '2-digit',
		minute: '2-digit'
	}).format(date);
}

/** Formats a `Date` as short weekday, numeric day, and short month. */
export function formatWeekdayDate(date: Date, locale: string): string {
	if (!(date instanceof Date) || Number.isNaN(date.getTime())) return '';
	return getFormatter(weekdayDateFormatters, locale, {
		weekday: 'short',
		day: 'numeric',
		month: 'short'
	}).format(date);
}
