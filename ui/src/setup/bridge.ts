import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Settings } from '../bridge/types.ts';

export type Mode = 'install' | 'update' | 'repair' | 'newer' | 'remove' | 'nothing';
export interface Start {
  mode: Mode;
  installed: string | null;
  version: string;
  folder: string;
  sizeKb: number;
  freeKb: number;
  /** Janitor runs and will be closed. */
  open: boolean;
  backups: number;
  settings: Pick<Settings, 'language' | 'brightness' | 'color' | 'customColor'>;
  displayLanguage: string;
  region: string;
}
export interface Row {
  name: string;
  sizeKb: number | null;
  icon: number;
  plate: string;
}
export interface Programs {
  count: number;
  above: Row[];
  below: Row[];
}
export type Phase = 'asking' | { working: number };
export type Why = 'denied' | 'open' | 'place' | 'windows';
export interface Stopped {
  why: Why;
  what?: string;
}

export interface Bridge {
  start(): Promise<Start>;
  programs(): Promise<Programs>;
  icon(row: Row): string;
  onPhase(tell: (phase: Phase) => void): Promise<unknown>;
  /** Both reject with `Stopped`. */
  install(desktop: boolean): Promise<void>;
  /** False if some of the data is still there. */
  remove(all: boolean): Promise<boolean>;
  showQuestion(): Promise<boolean>;
  openJanitor(): Promise<boolean>;
  /** Opens a filled in report in the browser. */
  report(work: string, what: string): Promise<boolean>;
  show(): void;
  minimize(): void;
  close(): void;
}

function createReal(): Bridge {
  const own = getCurrentWindow();
  return {
    start: () => invoke('start'),
    programs: () => invoke('programs'),
    icon: (row) => `http://icon.localhost/${row.icon}`,
    onPhase: (tell) => listen<Phase>('phase', ({ payload }) => tell(payload)),
    install: (desktop) => invoke('install', { desktop }),
    remove: (all) => invoke('remove', { all }),
    showQuestion: () => invoke('show_question'),
    openJanitor: () => invoke('open_janitor'),
    report: (work, what) => invoke('report', { work, what }),
    show: () => void invoke('show'),
    minimize: () => void own.minimize(),
    close: () => void own.close(),
  };
}

/** What a test decides. The rest stands for a PC with invented programs. */
export interface SetupFixture extends Partial<Omit<Start, 'settings'>> {
  settings?: Partial<Start['settings']>;
  programs?: Programs;
  stopped?: Stopped;
  /** The question of Windows stays open. */
  waits?: boolean;
  kept?: boolean;
}

const names = (all: string[]) => all.map((name, icon): Row => ({ name, icon, sizeKb: 40_000 * (icon + 3), plate: 'none' }));

function createFixture(): Bridge {
  const { settings, programs, stopped, waits, kept, ...rest } = (window as unknown as { __FIXTURE__?: SetupFixture }).__FIXTURE__ ?? {};
  const calls: unknown[][] = ((window as unknown as { __CALLS__: unknown[][] }).__CALLS__ = []);
  let tell = (_: Phase) => {};
  const work = async () => {
    tell('asking');
    if (waits) await new Promise(() => {});
    await new Promise((done) => setTimeout(done, 30));
    if (stopped?.why === 'denied') throw stopped;
    tell({ working: 0 });
    tell({ working: 0.5 });
    if (stopped) throw stopped;
    tell({ working: 1 });
  };
  return {
    start: async () => ({
      mode: 'install',
      installed: null,
      version: '0.1.0',
      folder: 'C:\\Program Files\\Janitor',
      sizeKb: 20_000,
      freeKb: 92_000_000,
      open: false,
      backups: 0,
      displayLanguage: 'de-CH',
      region: 'de-CH',
      ...rest,
      settings: { language: null, brightness: 'auto', color: 'night', customColor: '#d2478f', ...settings },
    }),
    programs: async () =>
      programs ?? {
        count: 25,
        above: names(['Atlas Writer', 'Cairn Maps', 'Dockyard', 'Ferry Notes', 'Glasshouse', 'Harbour Mail', 'Inkwell Notes']),
        below: names(['Kite Player', 'Lantern', 'Moorland Nights', 'Orchard', 'Paper Plane Mail', 'Pebble Studio', 'Quill']),
      },
    icon: () => 'data:image/gif;base64,R0lGODlhAQABAIAAAICAgAAAACwAAAAAAQABAAACAkQBADs=',
    onPhase: async (to) => (tell = to),
    install: async (desktop) => {
      calls.push(['install', desktop]);
      await work();
    },
    remove: async (all) => {
      calls.push(['remove', all]);
      await work();
      return !kept;
    },
    showQuestion: async () => (calls.push(['showQuestion']), false),
    openJanitor: async () => (calls.push(['openJanitor']), true),
    report: async (work, what) => (calls.push(['report', work, what]), true),
    show: () => void calls.push(['show']),
    minimize: () => void calls.push(['minimize']),
    close: () => void calls.push(['close']),
  };
}

export const bridge: Bridge = import.meta.env.MODE === 'fixture' ? createFixture() : createReal();
