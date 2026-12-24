import {
  checkAbout,
  checkBackups,
  checkCatalog,
  checkCleaned,
  checkDeviceList,
  checkHistory,
  checkJunk,
  checkMemory,
  checkOutside,
  checkReading,
  checkRemovePreview,
  checkReportInfo,
  checkRun,
  checkStartData,
  checkTraits,
  checkUpdates,
  type About,
  type Backup,
  type Bridge,
  type CatalogApp,
  type Cleaned,
  type Device,
  type Junk,
  type Listeners,
  type PreviewItem,
  type RemovePreview,
  type ReportInfo,
  type Run,
  type Settings,
  type StartData,
  type Update,
} from './types.ts';
import { START } from '../lib/widths.ts';
import { setLanguage } from '../texts/index.svelte.ts';

/** What differs from the plain preview. Items by id. */
export type PreviewFixture = Partial<Omit<RemovePreview, 'items'>> & { items?: Record<string, Partial<PreviewItem>> };

/** Fields of StartData. Settings only need what differs from the defaults. Tests may change the rest while the page is open. */
export type Fixture = Partial<Omit<StartData, 'settings'>> & {
  settings?: Partial<Settings>;
  run?: Run | null;
  preview?: PreviewFixture;
  /** Previews wait until the test calls __ANSWER__. */
  hold?: boolean;
  updates?: Update[];
  catalog?: CatalogApp[];
  /** What is known before winget answers. */
  atOnce?: CatalogApp[];
  /** What the whole catalog finds. */
  found?: CatalogApp[];
  about?: About | null;
  devices?: Device[];
  /** After the vendors were asked. */
  checkedDevices?: Device[];
  junk?: Junk[];
  cleaned?: Cleaned;
  history?: Run[];
  backups?: Backup[];
  reportInfo?: Partial<ReportInfo>;
  /** The last start broke. */
  crashed?: boolean;
  /** Codes these calls are rejected with. */
  fail?: Partial<Record<'preview' | 'start' | 'answer' | 'folder' | 'updates' | 'catalog' | 'search' | 'devices' | 'checkDevices' | 'openDevice' | 'junk' | 'clean' | 'history' | 'restore' | 'delete' | 'openReport' | 'capture' | 'copyPicture', string>>;
  /** These calls never return. */
  stuck?: string[];
  /** What closing a program returns. */
  closes?: boolean;
};

declare global {
  interface Window {
    __FIXTURE__: Fixture;
    /** Every call to the bridge, in order. */
    __CALLS__: unknown[][];
    /** Changes the language without going through the settings. */
    __SPEAK__: typeof setLanguage;
    /** Lets the preview with this number return, counted from 0. */
    __ANSWER__(call: number): void;
    __SEND__<K extends keyof Listeners>(event: K, data: Parameters<Listeners[K]>[0]): void;
  }
}

export const DEFAULTS: Settings = {
  language: null,
  brightness: 'auto',
  color: 'night',
  customColor: '#d2478f',
  window: null,
  panes: START.panes,
  columns: START.columns,
  align: 'left',
  sort: { field: 'size', ascending: false },
  offUpdates: [],
  keepBackups: 30,
  introSeen: true,
  installHelp: true,
};

const CHECKS: Partial<Record<keyof Listeners, (value: unknown) => unknown>> = { run: checkRun, outside: checkOutside, reading: checkReading, traits: checkTraits, memory: checkMemory };

// One grey pixel.
const PICTURE = 'data:image/gif;base64,R0lGODlhAQABAIAAAICAgAAAACwAAAAAAQABAAACAkQBADs=';

/** A picture as large as the window, with something to see in it. */
function drawing(): Promise<Blob> {
  const canvas = Object.assign(document.createElement('canvas'), { width: innerWidth, height: innerHeight });
  const pen = canvas.getContext('2d')!;
  pen.fillStyle = '#2b2f33';
  pen.fillRect(0, 0, innerWidth, innerHeight);
  pen.fillStyle = '#8b9299';
  for (let y = 70; y < innerHeight; y += 44) pen.fillRect(240, y, innerWidth - 640, 12);
  pen.fillRect(innerWidth - 340, 70, 240, 26);
  return new Promise((done) => canvas.toBlob((blob) => done(blob!), 'image/png'));
}

/** Stands in for Rust in the tests. */
export function createFixture(): Bridge {
  const calls: unknown[][] = (window.__CALLS__ = []);
  const call = (...parts: unknown[]) => void calls.push(parts);
  const failing = (what: keyof NonNullable<Fixture['fail']>) => {
    const code = window.__FIXTURE__.fail?.[what];
    // Tauri rejects with the plain text as well.
    if (code !== undefined) throw code;
  };
  const asked = async (what: keyof NonNullable<Fixture['fail']>, given?: unknown) => {
    call(what, given);
    if (window.__FIXTURE__.stuck?.includes(what)) await new Promise(() => {});
    failing(what);
  };
  window.__SPEAK__ = setLanguage;
  const waiting: (() => void)[] = [];
  window.__ANSWER__ = (n) => waiting[n]!();
  const preview = (ids: string[]): RemovePreview => {
    const { programs = [], preview: { items: own = {}, ...rest } = {} } = window.__FIXTURE__;
    const items = programs
      .filter((p) => ids.includes(p.id))
      .map((p): PreviewItem => ({ id: p.id, removal: p.removal, settingsKb: 2048, running: [], asksAgain: false, games: [], blocked: null, ...own[p.id] }));
    const going = items.filter((i) => !i.blocked);
    return {
      items,
      windows: going.filter((i) => i.removal === 'ownWindow' || i.removal === 'steam').length,
      neededKb: going.reduce((sum, i) => sum + (i.settingsKb ?? 0), 0),
      freeKb: 50_000_000,
      asksWindows: true,
      ...rest,
    };
  };
  let maximized = false;
  let tellMaximized = (_: boolean) => {};
  return {
    start: async () => {
      call('start');
      const { settings, run: _run, preview: _preview, hold: _hold, fail: _fail, closes: _closes, updates: _u, catalog: _c, atOnce: _o, found: _f, about: _a, devices: _d, checkedDevices: _cd, junk: _j, cleaned: _cl, history: _h, backups: _b, reportInfo: _ri, crashed: _cr, stuck: _s, ...rest } = window.__FIXTURE__;
      return checkStartData({
        programs: [],
        icons: [],
        displayLanguage: 'de-CH',
        region: 'de-CH',
        origin: 'existing',
        ...rest,
        settings: { ...DEFAULTS, ...settings },
      });
    },
    refresh: async () => call('refresh'),
    mark: (name) => call('mark', name),
    set: async (key, value) => call('set', key, structuredClone(value)),
    listen: async (listeners) => {
      call('listen');
      window.__SEND__ = (event, data) => {
        CHECKS[event]?.(data);
        (listeners[event] as (data: unknown) => void)(data);
      };
    },
    previewRemove: async (ids) => {
      call('previewRemove', ids);
      const { hold } = window.__FIXTURE__;
      const answer = preview(ids);
      if (hold) await new Promise<void>((done) => waiting.push(done));
      failing('preview');
      return checkRemovePreview(answer);
    },
    startRemove: async (ids) => {
      call('startRemove', ids);
      failing('start');
    },
    answer: async (answer) => {
      call('answer', answer);
      failing('answer');
    },
    leave: async () => call('leave'),
    stay: async () => call('stay'),
    run: async () => {
      call('run');
      return checkRun(window.__FIXTURE__.run ?? null);
    },
    closeProgram: async (id) => {
      call('closeProgram', id);
      return window.__FIXTURE__.closes ?? true;
    },
    openFolder: async (id) => {
      call('openFolder', id);
      failing('folder');
    },
    watchMemory: async (on) => call('watchMemory', on),
    updates: async () => {
      await asked('updates');
      return checkUpdates(window.__FIXTURE__.updates ?? []);
    },
    startUpdate: async (ids) => {
      call('startUpdate', ids);
      if (window.__FIXTURE__.stuck?.includes('start')) await new Promise(() => {});
      failing('start');
    },
    catalogAtOnce: async () => {
      call('catalogAtOnce');
      return checkCatalog(window.__FIXTURE__.atOnce ?? []);
    },
    catalog: async () => {
      await asked('catalog');
      return checkCatalog(window.__FIXTURE__.catalog ?? []);
    },
    searchCatalog: async (query) => {
      await asked('search', query);
      return checkCatalog(window.__FIXTURE__.found ?? []);
    },
    about: async (id) => {
      call('about', id);
      return checkAbout(window.__FIXTURE__.about ?? null);
    },
    openHomepage: async (id) => call('openHomepage', id),
    startInstall: async (ids) => {
      call('startInstall', ids);
      failing('start');
    },
    devices: async () => {
      await asked('devices');
      return checkDeviceList(window.__FIXTURE__.devices ?? []);
    },
    checkDevices: async (again) => {
      await asked('checkDevices', again);
      return checkDeviceList(window.__FIXTURE__.checkedDevices ?? window.__FIXTURE__.devices ?? []);
    },
    openDevice: (opens) => asked('openDevice', opens),
    junk: async () => {
      await asked('junk');
      return checkJunk(window.__FIXTURE__.junk ?? []);
    },
    clean: async (ids) => {
      await asked('clean', ids);
      return checkCleaned(window.__FIXTURE__.cleaned ?? { kb: 0, files: 0, kept: 0 });
    },
    restoreSettings: (backup, program) => asked('restore', [backup, program]),
    deleteBackup: (id) => asked('delete', id),
    history: async () => {
      await asked('history');
      return checkHistory(window.__FIXTURE__.history ?? []);
    },
    backups: async () => {
      call('backups');
      return checkBackups(window.__FIXTURE__.backups ?? []);
    },
    reportInfo: async () =>
      checkReportInfo({ version: '0.3.0', windows: 'Windows 11 25H2 (26300.1)', webview: '143.0.3650.75', winget: 'v1.30.320', installed: true, log: ['19:56:44 Remove: started'], crash: null, ...window.__FIXTURE__.reportInfo }),
    crashed: async () => window.__FIXTURE__.crashed ?? false,
    openReport: async (title, text, rest) => {
      call('openReport', title, text, rest);
      failing('openReport');
    },
    capture: async () => {
      // Whether the bar of the report would be in the picture.
      call('capture', !!document.querySelector('#aim')?.checkVisibility({ visibilityProperty: true }));
      failing('capture');
      return drawing();
    },
    copyPicture: async (picture) => {
      call('copyPicture', picture.size);
      failing('copyPicture');
    },
    copyText: async (text) => call('copyText', text),
    showPicture: async (picture) => call('showPicture', picture.size),
    icon: (_id, revision) => `${PICTURE}#${revision}`,
    window: {
      minimize: () => call('minimize'),
      maximize: () => {
        call('maximize');
        tellMaximized((maximized = !maximized));
      },
      close: () => call('close'),
      onMaximized: (tell) => {
        tellMaximized = tell;
        tell(maximized);
      },
    },
  };
}
