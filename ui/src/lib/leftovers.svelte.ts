import { SvelteMap } from 'svelte/reactivity';
import { bridge } from '../bridge/index.ts';
import type { Leftover, Leftovers as Found, Stayed } from '../bridge/types.ts';
import { troubleText } from './ai.ts';
import type { Said } from './removal.ts';
import type { Key } from '../texts/index.svelte.ts';

/** So many at a time, so that the first answers are there soon. */
const AT_ONCE = 10;

export type Shown = 'sure' | 'settings' | 'unclear';

const WHY = {
  home: 'leftWhyHome',
  named: 'leftWhyNamed',
  installer: 'leftWhyInstaller',
  installerFolder: 'leftWhyInstallerFolder',
  starts: 'leftWhyStarts',
  name: 'leftWhyName',
  similar: 'leftWhySimilar',
} as const;
const BUT = {
  other: 'leftButOther',
  personal: 'leftButPersonal',
  link: 'leftButLink',
  vendor: 'leftButVendor',
  common: 'leftButCommon',
  shared: 'leftButShared',
  unreadable: 'leftButUnreadable',
  rights: 'leftButRights',
} as const;

function sentence(code: string, words: Record<string, Said[0]>): Said {
  const colon = code.indexOf(':');
  const [word, x] = colon < 0 ? [code, ''] : [code.slice(0, colon), code.slice(colon + 1)];
  return Object.hasOwn(words, word) ? [words[word]!, { x }] : ['noteUnknown', { x: code }];
}

/** Why it is in the list, and what speaks against it. */
export const reasons = ({ why, but }: Pick<Leftover, 'why' | 'but'>): Said[] => [sentence(why, WHY), ...(but ? [sentence(but, BUT)] : [])];

/** The last part says most, the rest stands below it. */
export const short = (path: string): string => path.split('\\').findLast((part) => part !== '') ?? path;

/** What removed programs left behind, and what the person wants to do about it. Always about one backup. */
export class Leftovers {
  backup = $state<number | null>(null);
  /** Null until the first answer. */
  found = $state.raw<Found | null>(null);
  failed = $state(false);
  clearing = $state(false);
  /** How many went, and what stayed. */
  cleared = $state.raw<{ n: number; stayed: Stayed[] } | null>(null);
  /** Code why it did not work. */
  error = $state<string | null>(null);
  /** What the own AI says, by mark. */
  said = new SvelteMap<string, string>();
  asking = $state(false);
  /** Why it said nothing. */
  trouble = $state<Key | null>(null);
  /** What the person has switched on or off, by mark. */
  #own = new SvelteMap<string, boolean>();
  #newest = 0;

  chosen = $derived((this.found?.finds ?? []).filter((f) => this.wants(f)));
  /** Something in the list can be chosen. */
  any = $derived((this.found?.finds ?? []).some((f) => f.group !== 'untouched'));
  unexplained = $derived((this.found?.finds ?? []).filter((f) => f.group === 'unclear' && !this.said.has(f.mark)));
  asks = $derived((this.found?.asksWindows ?? false) && this.chosen.some((f) => f.machine));

  group(group: Leftover['group']): Leftover[] {
    return (this.found?.finds ?? []).filter((f) => f.group === group);
  }
  /** Only what surely belongs to it is chosen from the start. */
  wants(find: Leftover): boolean {
    return find.group !== 'untouched' && (this.#own.get(find.mark) ?? find.group === 'sure');
  }
  toggle(find: Leftover): void {
    if (!this.clearing) this.#own.set(find.mark, !this.wants(find));
  }

  /** Looks at the leftovers of this backup, once. */
  show(backup: number): void {
    if (this.backup === backup || this.clearing) return;
    this.hide();
    this.backup = backup;
    void this.load();
  }
  hide(): void {
    if (this.clearing) return;
    this.#newest++;
    this.backup = this.found = this.cleared = this.error = this.trouble = null;
    this.failed = this.asking = false;
    this.#own.clear();
    this.said.clear();
  }

  async load(): Promise<void> {
    if (this.backup === null) return;
    const mine = ++this.#newest;
    this.failed = false;
    try {
      const found = await bridge.leftovers(this.backup);
      if (mine === this.#newest) this.found = found;
    } catch (e) {
      console.error(e);
      if (mine !== this.#newest) return;
      this.found = null;
      this.failed = true;
    }
  }

  /** Asks the own AI about what is unclear. The answers are only text. */
  async ask(): Promise<void> {
    const { backup } = this;
    if (this.asking || backup === null) return;
    const marks = this.unexplained.map((f) => f.mark);
    this.asking = true;
    this.trouble = null;
    try {
      for (let i = 0; i < marks.length; i += AT_ONCE) {
        const said = await bridge.explainLeftovers(backup, marks.slice(i, i + AT_ONCE));
        // The person has gone on meanwhile.
        if (this.backup !== backup) return;
        for (const { mark, text } of said) this.said.set(mark, text);
        if (!said.length) this.trouble = troubleText('answer');
      }
    } catch (e) {
      if (this.backup === backup) this.trouble = troubleText(e);
    }
    if (this.backup === backup) this.asking = false;
  }

  async clear(): Promise<void> {
    if (this.clearing || this.backup === null || !this.chosen.length) return;
    const marks = this.chosen.map((f) => f.mark);
    this.clearing = true;
    this.error = this.cleared = null;
    try {
      const stayed = await bridge.clearLeftovers(this.backup, marks);
      this.cleared = { n: marks.length - stayed.length, stayed };
      // What stayed is not chosen again by itself.
      for (const mark of marks) this.#own.set(mark, false);
    } catch (e) {
      console.error(e);
      this.error = String(e);
    }
    await this.load();
    this.clearing = false;
  }
}
