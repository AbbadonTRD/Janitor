import { language, t } from '../texts/index.svelte.ts';

const UNIT = { de: ['MB', 'GB'], en: ['MB', 'GB'], fr: ['Mo', 'Go'], it: ['MB', 'GB'] } as const;

let numbers = { whole: new Intl.NumberFormat(), tenth: new Intl.NumberFormat() };
let counts = new Intl.NumberFormat();
let dates = new Intl.DateTimeFormat();
let times = new Intl.DateTimeFormat(undefined, { timeStyle: 'short' });

/** Dates and numbers follow the region of Windows, not the language of the app. */
export function setRegion(region: string): void {
  let locale: string | undefined = region;
  try {
    Intl.getCanonicalLocales(region);
  } catch {
    locale = undefined;
  }
  const number = (digits: number) =>
    new Intl.NumberFormat(locale, { useGrouping: false, minimumFractionDigits: digits, maximumFractionDigits: digits });
  numbers = { whole: number(0), tenth: number(1) };
  counts = new Intl.NumberFormat(locale);
  dates = new Intl.DateTimeFormat(locale, { year: 'numeric', month: '2-digit', day: '2-digit', timeZone: 'UTC' });
  times = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
}

/** Large numbers in groups of three. */
export const count = (n: number): string => counts.format(n);

/** The time of day of a moment. */
export const time = (moment: number): string => times.format(moment);

export function size(kb: number | null): string {
  if (kb === null) return t('unknown');
  const [small, large] = UNIT[language()];
  const mb = Math.max(1, Math.round(kb / 1024));
  if (mb < 1024) return `${numbers.whole.format(mb)} ${small}`;
  const gb = Math.round(mb / 102.4) / 10;
  return `${(gb < 10 ? numbers.tenth : numbers.whole).format(gb)} ${large}`;
}

const NAMED = 3;

/** Names in a row. The first ones are enough, the rest is a number. */
export function join(names: string[]): string {
  const extra = names.length - NAMED;
  // One left over takes no more room than saying so.
  if (extra > 1) return t('andMore', { L: names.slice(0, NAMED).join(', '), n: extra });
  return new Intl.ListFormat(language() === 'en' ? 'en-GB' : language()).format(names);
}

/** `iso` is YYYY-MM-DD. */
export function date(iso: string | null): string {
  const time = iso === null ? NaN : Date.parse(iso);
  return Number.isNaN(time) ? '' : dates.format(time);
}
