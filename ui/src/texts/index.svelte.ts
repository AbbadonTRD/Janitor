import type { Language } from '../bridge/types.ts';
import { de } from './de.ts';
import { en } from './en.ts';
import { fr } from './fr.ts';
import { it } from './it.ts';

export interface Plural {
  one: string;
  other: string;
}
export type Key = keyof typeof de;
/** Every language has to fulfil this, otherwise the build fails. */
export type Texts = { [K in Key]: (typeof de)[K] extends string ? string : Plural };

const TEXTS: Record<Language, Texts> = { de, en, fr, it };

let current = $state<Language>('en');

export const language = (): Language => current;
export function setLanguage(language: Language): void {
  current = language;
}

/** French puts a narrow fixed space before : ? ! and inside « ». */
const polish = (s: string) =>
  current === 'fr' ? s.replace(/ ([:?!»])/g, '\u202f$1').replace(/« /g, '«\u202f') : s;

/** `n` also chooses between one and many. */
export function t(key: Key, values: Record<string, string | number> = {}): string {
  const entry: string | Plural = TEXTS[current][key];
  const text =
    typeof entry === 'string'
      ? entry
      : entry[new Intl.PluralRules(current).select(Number(values.n)) === 'one' ? 'one' : 'other'];
  return polish(text).replace(/\{(\w)\}/g, (all, name: string) => String(values[name] ?? all));
}
