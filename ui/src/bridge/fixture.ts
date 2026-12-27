import {
  checkAbout,
  checkBackups,
  checkCatalog,
  checkFound,
  checkCleaned,
  checkDeviceList,
  checkExplained,
  checkHistory,
  checkHits,
  checkJunk,
  checkLeftovers,
  checkManagers,
  checkMaybe,
  checkMemory,
  checkModels,
  checkOpened,
  checkOutside,
  checkPackages,
  checkReading,
  checkRemovePreview,
  checkReportInfo,
  checkRun,
  checkSaved,
  checkStartData,
  checkStayed,
  checkTraits,
  checkUpdates,
  type About,
  type AiService,
  type Backup,
  type Bridge,
  type CatalogApp,
  type Cleaned,
  type Device,
  type Hit,
  type Junk,
  type Leftovers,
  type Listeners,
  type ManagerPackage,
  type OpenedList,
  type PackageManager,
  type PreviewItem,
  type RemovePreview,
  type ReportInfo,
  type Run,
  type SavedList,
  type Settings,
  type StartData,
  type Stayed,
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
  /** winget thinks until this is false again. */
  thinking?: boolean;
  /** What is known before winget answers. */
  atOnce?: CatalogApp[];
  /** What the whole catalog finds. */
  found?: CatalogApp[];
  /** How many there really are, if not all are in `found`. */
  total?: number;
  /** How many apps there are in all. */
  size?: number;
  /** The whole catalog by name, given out in parts of 120. */
  whole?: CatalogApp[];
  /** What winget says about single apps. */
  details?: CatalogApp[];
  about?: About | null;
  managers?: PackageManager[];
  /** These three by the key of the manager. */
  packages?: Record<string, ManagerPackage[]>;
  managerUpdates?: Record<string, Update[]>;
  managerHits?: Record<string, Hit[]>;
  /** The program behind a manager. */
  managerProgram?: Record<string, string>;
  /** Packages without a program in them. */
  parts?: string[];
  /** Codes of managers that give no answer. */
  silent?: Record<string, string>;
  saved?: SavedList | null;
  opened?: Partial<OpenedList>;
  devices?: Device[];
  /** After the vendors were asked. */
  checkedDevices?: Device[];
  junk?: Junk[];
  cleaned?: Cleaned;
  history?: Run[];
  backups?: Backup[];
  leftovers?: Partial<Leftovers>;
  /** What did not work, for clearing and for bringing back. */
  stayed?: Stayed[];
  reportInfo?: Partial<ReportInfo>;
  /** The last start broke. */
  crashed?: boolean;
  /** What Ollama has. */
  models?: string[];
  /** The services with a key in Windows. */
  keys?: AiService[];
  /** What the AI says, by mark. */
  explained?: Record<string, string>;
  /** Codes these calls are rejected with. */
  fail?: Partial<Record<'preview' | 'start' | 'answer' | 'folder' | 'updates' | 'catalog' | 'managers' | 'search' | 'saveList' | 'openList' | 'browse' | 'details' | 'devices' | 'checkDevices' | 'openDevice' | 'junk' | 'clean' | 'history' | 'restore' | 'delete' | 'leftovers' | 'clear' | 'bringBack' | 'openReport' | 'reportInfo' | 'sendReport' | 'capture' | 'copyPicture' | 'aiModels' | 'aiSaveKey' | 'aiDeleteKey' | 'explain', string>>;
  /** These calls never return. */
  stuck?: string[];
  /** These answer only after so many milliseconds, by the call and the key of the manager. */
  late?: Record<string, number>;
  /** What closing a program returns, for all or by id. */
  closes?: boolean | Record<string, boolean>;
  /** Closing only ends with `__ANSWER__`. */
  holdClose?: boolean;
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
  ai: null,
  managers: {},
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
  const later = (what: string) => new Promise((done) => setTimeout(done, window.__FIXTURE__.late?.[what] ?? 0));
  /** Asks one of the package managers. */
  const manager = async (what: string, key: string, ...given: unknown[]) => {
    call(what, key, ...given);
    if (window.__FIXTURE__.stuck?.includes(`${what} ${key}`)) await new Promise(() => {});
    await later(`${what} ${key}`);
    const code = window.__FIXTURE__.silent?.[key];
    if (code !== undefined) throw code;
  };
  window.__SPEAK__ = setLanguage;
  const waiting: (() => void)[] = [];
  window.__ANSWER__ = (n) => waiting[n]!();
  const preview = (ids: string[]): RemovePreview => {
    const { programs = [], preview: { items: own = {}, ...rest } = {} } = window.__FIXTURE__;
    const items = programs
      .filter((p) => ids.includes(p.id))
      .map((p): PreviewItem => ({ id: p.id, removal: p.removal, settingsKb: 2048, running: [], asksAgain: false, others: [], blocked: null, ...own[p.id] }));
    const going = items.filter((i) => !i.blocked);
    return {
      items,
      windows: going.filter((i) => i.removal === 'ownWindow' || i.removal === 'steam').length,
      neededKb: going.reduce((sum, i) => sum + (i.settingsKb ?? 0), 0),
      freeKb: 50_000_000,
      asksWindows: true,
      restorePoint: false,
      ...rest,
    };
  };
  let maximized = false;
  let tellMaximized = (_: boolean) => {};
  return {
    start: async () => {
      call('start');
      const { settings, run: _run, preview: _preview, hold: _hold, fail: _fail, closes: _closes, holdClose: _hc, updates: _u, catalog: _c, thinking: _t, atOnce: _o, found: _f, total: _tt, whole: _w, size: _sz, details: _dt, about: _a, managers: _mg, packages: _pk, managerUpdates: _mu, managerHits: _mh, managerProgram: _mp, silent: _si, saved: _sv, opened: _op, devices: _d, checkedDevices: _cd, junk: _j, cleaned: _cl, history: _h, backups: _b, leftovers: _l, stayed: _st, reportInfo: _ri, crashed: _cr, models: _m, keys: _k, explained: _e, stuck: _s, ...rest } = window.__FIXTURE__;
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
      const { closes = true, holdClose } = window.__FIXTURE__;
      if (holdClose) await new Promise<void>((done) => waiting.push(done));
      return typeof closes === 'boolean' ? closes : (closes[id] ?? true);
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
    startUpdate: async (ids, shown) => {
      call('startUpdate', ids);
      if (shown) call('shown', ids);
      if (window.__FIXTURE__.stuck?.includes('start')) await new Promise(() => {});
      failing('start');
    },
    catalogAtOnce: async () => {
      call('catalogAtOnce');
      return checkCatalog(window.__FIXTURE__.atOnce ?? []);
    },
    catalogSize: async () => window.__FIXTURE__.size ?? 17_671,
    catalog: async () => {
      await asked('catalog');
      while (window.__FIXTURE__.thinking) await new Promise((done) => setTimeout(done, 20));
      return checkCatalog(window.__FIXTURE__.catalog ?? []);
    },
    searchCatalog: async (query) => {
      await asked('search', query);
      const apps = window.__FIXTURE__.found ?? [];
      return checkFound({ apps, total: window.__FIXTURE__.total ?? apps.length });
    },
    browseCatalog: async (start) => {
      await asked('browse', start);
      const whole = window.__FIXTURE__.whole ?? [];
      return checkFound({ apps: whole.slice(start, start + 120), total: whole.length });
    },
    catalogDetails: async (ids) => {
      await asked('details', ids);
      return checkCatalog((window.__FIXTURE__.details ?? []).filter((a) => ids.includes(a.id)));
    },
    about: async (id) => {
      call('about', id);
      return checkAbout(window.__FIXTURE__.about ?? null);
    },
    openHomepage: async (id) => call('openHomepage', id),
    startInstall: async (ids, shown) => {
      call('startInstall', ids);
      if (shown) call('shown', ids);
      if (window.__FIXTURE__.stuck?.includes('start')) await new Promise(() => {});
      failing('start');
    },
    managers: async () => {
      await asked('managers');
      return checkManagers(window.__FIXTURE__.managers ?? []);
    },
    managerPackages: async (key) => {
      await manager('managerPackages', key);
      return checkPackages(window.__FIXTURE__.packages?.[key] ?? []);
    },
    managerUpdates: async (key) => {
      await manager('managerUpdates', key);
      return checkUpdates(window.__FIXTURE__.managerUpdates?.[key] ?? []);
    },
    managerSearch: async (key, query) => {
      const hits = window.__FIXTURE__.managerHits?.[key] ?? [];
      await manager('managerSearch', key, query);
      return checkHits(hits);
    },
    managerProgram: async (key) => {
      call('managerProgram', key);
      return checkMaybe(window.__FIXTURE__.managerProgram?.[key] ?? null);
    },
    packageHasProgram: async (id) => {
      call('packageHasProgram', id);
      return !window.__FIXTURE__.parts?.includes(id);
    },
    packageCommand: async (kind, id) => {
      call('packageCommand', kind, id);
      return `${kind} ${id}`;
    },
    startUninstall: async (ids) => {
      call('startUninstall', ids);
      failing('start');
    },
    saveList: async (ids, name) => {
      call('saveList', ids, name);
      failing('saveList');
      const { saved = { file: `${name}.ubundle`, apps: ids.length, left: [], silent: [], off: [] } } = window.__FIXTURE__;
      return checkSaved(saved);
    },
    openList: async (text) => {
      call('openList', text);
      if (window.__FIXTURE__.stuck?.includes('openList')) await new Promise(() => {});
      await later('openList');
      failing('openList');
      return checkOpened({ apps: [], ignored: [], commands: false, ...window.__FIXTURE__.opened });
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
    leftovers: async (backup) => {
      await asked('leftovers', backup);
      return checkLeftovers({ finds: [], restart: [], asksWindows: false, ...window.__FIXTURE__.leftovers });
    },
    explainLeftovers: async (backup, marks) => {
      await asked('explain', [backup, marks]);
      const said = window.__FIXTURE__.explained ?? {};
      return checkExplained(marks.filter((mark) => mark in said).map((mark) => ({ mark, text: said[mark]! })));
    },
    clearLeftovers: async (backup, marks) => {
      await asked('clear', [backup, marks]);
      return checkStayed(window.__FIXTURE__.stayed ?? []);
    },
    restoreLeftovers: async (backup, program) => {
      await asked('bringBack', [backup, program]);
      return checkStayed(window.__FIXTURE__.stayed ?? []);
    },
    openRestore: async () => call('openRestore'),
    history: async () => {
      await asked('history');
      return checkHistory(window.__FIXTURE__.history ?? []);
    },
    backups: async () => {
      call('backups');
      return checkBackups(window.__FIXTURE__.backups ?? []);
    },
    reportInfo: async () => {
      await asked('reportInfo');
      return checkReportInfo({ version: '0.3.0', windows: 'Windows 11 25H2 (26300.1)', webview: '143.0.3650.75', winget: 'v1.30.320', installed: true, log: ['19:56:44 Remove: started'], crash: null, sends: false, ...window.__FIXTURE__.reportInfo });
    },
    crashed: async () => window.__FIXTURE__.crashed ?? false,
    openReport: async (title, text, rest) => {
      call('openReport', title, text, rest);
      failing('openReport');
    },
    sendReport: async (title, text, rest, contact, picture) => {
      call('sendReport', title, text, rest, contact, picture);
      if (window.__FIXTURE__.stuck?.includes('sendReport')) await new Promise(() => {});
      failing('sendReport');
      return '17';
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
    aiModels: async () => {
      await asked('aiModels');
      return checkModels(window.__FIXTURE__.models ?? []);
    },
    aiHasKey: async (service) => {
      call('aiHasKey', service);
      return window.__FIXTURE__.keys?.includes(service) ?? false;
    },
    // Only how long it is, like in Rust nobody gets to see it again.
    aiSaveKey: (service, key) => asked('aiSaveKey', [service, key.length]),
    aiDeleteKey: (service) => asked('aiDeleteKey', service),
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
