// Words, numbers, dates and durations in the user's language and calendar.
import en from '../i18n/en.json';
import fa from '../i18n/fa.json';
import persian from '../i18n/persian-input.json';
import { productName, version as productVersion } from '../../../src-tauri/tauri.conf.json';

export { productName, productVersion };

export type Key = keyof typeof en;
type Words = Record<Key, string>;
type Values = Record<string, string | number>;

const WORDS: Record<string, Words> = { en, fa };

export const locale = $state({ language: 'en', calendar: 'gregorian' });

/** In that language itself. */
export const languageName = (language: string) => WORDS[language]['language.name'];

const tag = (extra = '') => (locale.language === 'fa' ? 'fa-IR' : 'en-GB') + extra;

const formats = new Map<string, Intl.DateTimeFormat>();
function formatter(options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const name = tag(`-u-ca-${locale.calendar === 'jalali' ? 'persian' : 'gregory'}`);
  const key = name + JSON.stringify(options);
  let f = formats.get(key);
  if (!f) formats.set(key, (f = new Intl.DateTimeFormat(name, options)));
  return f;
}
const format = (date: Date, options: Intl.DateTimeFormatOptions) => formatter(options).format(date);

const PERSIAN_ZERO = 0x06f0;
const ARABIC_ZERO = 0x0660;
const WRITTEN = new Set(['name', 'title', 'text', 'message']);

/** Digits of the language, without grouping. */
export const num = (n: number | string) =>
  locale.language === 'fa' ? String(n).replace(/\d/g, (d) => String.fromCharCode(PERSIAN_ZERO + Number(d))) : String(n);

/** The same digits as plain ones, whichever were typed. */
const plainDigits = (text: string) =>
  text.replace(/[\u06f0-\u06f9]/g, (d) => String(d.charCodeAt(0) - PERSIAN_ZERO)).replace(/[\u0660-\u0669]/g, (d) => String(d.charCodeAt(0) - ARABIC_ZERO));

/** A whole number in Persian, Arabic or Latin digits. */
export function readNumber(text: string): number | null {
  const plain = plainDigits(text).trim();
  return /^\d{1,9}$/.test(plain) ? Number(plain) : null;
}

export function t(key: Key, values: Values = {}): string {
  return WORDS[locale.language][key].replace(/\{(\w+)\}/g, (_, name) => {
    if (name === 'app') return productName;
    const v = values[name];
    // What people wrote keeps its own direction and leaves the sentence alone.
    if (WRITTEN.has(name)) return `\u2068${v}\u2069`;
    return typeof v === 'number' ? num(v) : String(v ?? '');
  });
}

/** Picks between `key.one` and `key.other`. */
export const tn = (key: string, n: number, values: Values = {}) =>
  t(`${key}.${n === 1 ? 'one' : 'other'}` as Key, { n, ...values });

// Due dates are wall-clock texts: "2026-03-05" or "2026-03-05T10:00".
export const parseDay = (text: string) => new Date(text.slice(0, 10) + 'T12:00');
export const dayText = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
export function addDays(day: string, n: number): string {
  const d = parseDay(day);
  d.setDate(d.getDate() + n);
  return dayText(d);
}
export const timeOf = (text: string) => (text.length > 10 ? text.slice(11, 16) : '');

/** Minutes since midnight as a due date has them: "09:30". */
export const clockTime = (minutes: number) => [Math.floor(minutes / 60), minutes % 60].map((n) => String(n).padStart(2, '0')).join(':');

const yearOf = (day: string) => formatter({ year: 'numeric' }).formatToParts(parseDay(day)).find((p) => p.type === 'year')?.value;
/** Says the year of a day that is in another one and not near. */
function dated(day: string, text: string): string {
  const now = dayText(new Date());
  const far = Math.abs(parseDay(day).getTime() - parseDay(now).getTime()) > 180 * 86400000;
  return far && yearOf(day) !== yearOf(now) ? `${text} ${yearOf(day)}` : text;
}
export const longDay = (day: string) =>
  dated(day, format(parseDay(day), { weekday: 'long', day: 'numeric', month: 'long' }).replace('\u060c', ''));
/** "January 2026". Windows puts the year of the Persian calendar first and adds
    eras, which nobody writes. */
export const monthTitle = (day: string) => {
  const all = formatter({ month: 'long', year: 'numeric' }).formatToParts(parseDay(day));
  return ['month', 'year'].map((type) => all.find((p) => p.type === type)?.value).join(' ');
};
/** "mon", "tue" as the language writes them, one after the other. */
export const languageList = (weekdays: string[]) => {
  const names = weekdays.map((w) => format(parseDay(addDays('2026-01-04', ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'].indexOf(w))), { weekday: 'short' }));
  // Persian has no comma before its "and".
  return new Intl.ListFormat(tag(), { type: 'unit', style: 'short' }).format(names).replace(/\u060c(?= \u0648 )/, '');
};
export const shortDay = (day: string) => dated(day, format(parseDay(day), { day: 'numeric', month: 'short' }));
/** "21 – 27 Dec". The month is only said twice where there are two. */
export const spanTitle = (from: string, to: string) => `${parts(from).month === parts(to).month ? dayNumber(from) : shortDay(from)} \u2013 ${shortDay(to)}`;
export const weekdayLong = (day: string) => format(parseDay(day), { weekday: 'long' });
/** Persian has no short names, only whole ones and letters, so it takes the
    letters where columns are tight. */
export const weekdayShort = (day: string, tight = false) => format(parseDay(day), { weekday: tight && locale.language === 'fa' ? 'narrow' : 'short' });
export const monthShort = (day: string) => format(parseDay(day), { month: 'short' });
/** The names of the days, Sunday first. */
export const weekdayNames = () => Array.from({ length: 7 }, (_, i) => format(parseDay(addDays('2026-01-04', i)), { weekday: 'long' }));
export const dayNumber = (day: string) => format(parseDay(day), { day: 'numeric' });
export const weekdayName = (day: string) => format(parseDay(day), { weekday: 'narrow' });

/** Day of the month and month in the chosen calendar, for laying out a month. */
export function parts(day: string): { day: number; month: number } {
  const calendar = locale.calendar === 'jalali' ? 'persian' : 'gregory';
  const list = new Intl.DateTimeFormat(`en-u-ca-${calendar}`, { day: 'numeric', month: 'numeric' }).formatToParts(parseDay(day));
  const get = (type: string) => Number(list.find((p) => p.type === type)?.value);
  return { day: get('day'), month: get('month') };
}

export function relativeDay(day: string, today: string): string {
  day = day.slice(0, 10);
  if (day === today) return t('today');
  if (day === addDays(today, 1)) return t('tomorrow');
  if (day === addDays(today, -1)) return t('yesterday');
  const near = day > today && day < addDays(today, 7);
  return near ? weekdayLong(day) : shortDay(day);
}

export function when(text: string, today: string): string {
  const time = timeOf(text);
  const day = relativeDay(text, today);
  return time ? `${day} ${num(time)}` : day;
}

export function duration(minutes: number): string {
  const total = Math.round(minutes);
  const h = Math.floor(total / 60);
  const m = total % 60;
  if (!h) return t('duration.m', { m });
  return m ? t('duration.hm', { h, m }) : t('duration.h', { h });
}

/** A running clock: 0:07:32 */
export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, '0');
  return num(`${Math.floor(s / 3600)}:${two(Math.floor(s / 60) % 60)}:${two(s % 60)}`);
}

const amount = (words: string[]) => String.raw`(\d+(?:\.\d+)?)\s*(?:${words.join('|')})`;
const DURATION = new RegExp(
  String.raw`^(?:${amount(['h\\w*', ...persian.hours])})?\s*(?:${persian.and}\s*)?(?:${amount(['m\\w*', ...persian.minutes])})?$`,
  'i',
);

/** "45m", "1h 30m", "1.5h", the same in Persian, or bare minutes. */
export function readDuration(text: string): number | null | undefined {
  const plain = plainDigits(text).replace('\u066b', '.').trim();
  if (!plain) return null;
  if (/^\d+(\.\d+)?$/.test(plain)) return Number(plain);
  const m = DURATION.exec(plain);
  return m && (m[1] || m[2]) ? Number(m[1] ?? 0) * 60 + Number(m[2] ?? 0) : undefined;
}
