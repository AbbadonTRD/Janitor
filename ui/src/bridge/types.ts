/** What Rust sends, see core/src/start_data.rs and core/src/run.rs. contract/start-data.json keeps both sides honest. */

export const LANGUAGES = ['de', 'en', 'fr', 'it'] as const;
export const BRIGHTNESS = ['auto', 'light', 'dark'] as const;
export const COLORS = ['night', 'green', 'indigo', 'blue', 'teal', 'amber', 'coral', 'magenta', 'graphite', 'custom'] as const;
export const GROUPS = ['games', 'apps', 'drivers', 'runtimes'] as const;
export const REMOVALS = ['entryOnly', 'noUninstaller', 'steam', 'silent', 'ownWindow', 'driveMissing'] as const;
export const SORT_FIELDS = ['name', 'version', 'size', 'installed', 'removal'] as const;
const KINDS = ['msi', 'inno', 'nsis', 'steam', 'store', 'wingetPortable', 'other'] as const;
const ORIGINS = ['new', 'existing', 'replaced', 'newerVersion', 'locked'] as const;
const PLATES = ['none', 'white', 'black'] as const;
const SCOPES = ['user', 'machine', 'unknown'] as const;
export const APP_GROUPS = ['browsers', 'communication', 'media', 'design', 'games', 'office', 'ai', 'code', 'network', 'tools', 'skills'] as const;
const DEVICES = ['graphics', 'chipset', 'network', 'sound'] as const;
const DEVICE_STATES = ['current', 'new', 'nothingNewer', 'notFound', 'couldNotCheck', 'askVendor', 'notChecked'] as const;
const NEEDS = ['linux', 'linker'] as const;
const OPENS = ['adrenalin', 'amdInstallManager', 'intel', 'nvidia', 'windowsUpdate'] as const;
const JUNK = ['temp', 'browserCaches', 'updaters', 'crashes', 'shaders', 'bin'] as const;
const STAGES = ['registry', 'store', 'icons', 'sizes', 'done'] as const;
const RUN_KINDS = ['remove', 'update', 'install', 'uninstall', 'restore'] as const;
const RUN_PHASES = ['consent', 'backup', 'askNoPoint', 'working', 'done', 'denied', 'nothingSaved'] as const;
const ITEM_STATES = ['waiting', 'running', 'done', 'stillThere', 'skipped', 'failed', 'notSaved', 'restart'] as const;
const BLOCKED = ['needsSetup', 'driveMissing', 'noCommand', 'itself'] as const;
export const AI_SERVICES = ['ollama', 'claude', 'chatGpt'] as const;
/** Why the AI of the person said nothing. */
export const AI_TROUBLES = ['off', 'noKey', 'wrongKey', 'noCredit', 'busy', 'offline', 'notRunning', 'noModel', 'time', 'answer'] as const;
const RESTORE_POINTS = ['made', 'exists', 'off', 'failed'] as const;
const FIND_KINDS = ['folder', 'file', 'key', 'autostart', 'shortcut', 'entry'] as const;
const FIND_GROUPS = ['sure', 'settings', 'unclear', 'untouched'] as const;

export type Language = (typeof LANGUAGES)[number];
export type Brightness = (typeof BRIGHTNESS)[number];
export type ColorName = (typeof COLORS)[number];
export type Group = (typeof GROUPS)[number];
export type Removal = (typeof REMOVALS)[number];
export type SortField = (typeof SORT_FIELDS)[number];
export type Origin = (typeof ORIGINS)[number];
export type Plate = (typeof PLATES)[number];
export type AppGroup = (typeof APP_GROUPS)[number];
export type DeviceState = (typeof DEVICE_STATES)[number];
export type JunkKind = (typeof JUNK)[number];
export type RunKind = (typeof RUN_KINDS)[number];
export type RunPhase = (typeof RUN_PHASES)[number];
export type ItemState = (typeof ITEM_STATES)[number];
/** `finish` closes the result. It is a command of its own in Rust. */
export type Answer = 'goOn' | 'cancel' | 'again' | 'skip' | 'stopAll' | 'pause' | 'showWindow' | 'wait' | 'endAndGoOn' | 'finish' | 'showQuestion';
export type Root = 'hklm64' | 'hklm32' | 'hkcu' | 'store';

export interface Program {
  id: string;
  name: string;
  version: string | null;
  publisher: string | null;
  sizeKb: number | null;
  sizeMeasured: boolean;
  /** YYYY-MM-DD */
  installed: string | null;
  location: string | null;
  command: string | null;
  quietCommand: string | null;
  iconSource: string | null;
  kind: (typeof KINDS)[number];
  group: Group;
  removal: Removal;
}

export interface Sort {
  field: SortField;
  ascending: boolean;
}

export interface Panes {
  left: number;
  right: number;
}

/** How the columns stand, except for the name. */
export const ALIGNS = ['left', 'center', 'right'] as const;
export type Align = (typeof ALIGNS)[number];

export interface WindowState {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export type AiService = (typeof AI_SERVICES)[number];
export type AiTrouble = (typeof AI_TROUBLES)[number];
/** Its key is not in here, Windows keeps it. */
export interface AiChoice {
  service: AiService;
  /** Only Ollama has a choice. */
  model: string | null;
}

export interface Settings {
  /** null follows Windows. */
  language: Language | null;
  brightness: Brightness;
  color: ColorName;
  customColor: string;
  /** null puts the window back to its first size and place. */
  window: WindowState | null;
  panes: Panes;
  /** Version, size, installed, removal. The name takes the rest. */
  columns: number[];
  align: Align;
  sort: Sort;
  /** Updates by id the person does not want. */
  offUpdates: string[];
  /** Days, null keeps them forever. */
  keepBackups: 30 | 90 | null;
  /** The introduction was finished or skipped. */
  introSeen: boolean;
  /** The explanation on the page with the apps is still open. */
  installHelp: boolean;
  /** null is off. */
  ai: AiChoice | null;
  /** Package managers that somebody switched on or off. All others are as Janitor thinks best. */
  managers: Record<string, boolean>;
}

export interface IconMessage {
  id: string;
  plate: Plate;
}

export interface StartData {
  programs: Program[];
  icons: IconMessage[];
  settings: Settings;
  displayLanguage: string;
  region: string;
  origin: Origin;
}

export interface Change {
  added: Program[];
  changed: Program[];
  removed: string[];
}

export interface PreviewItem {
  id: string;
  removal: Removal;
  /** null: no settings found. */
  settingsKb: number | null;
  /** Names of its processes that are open. */
  running: string[];
  /** Windows asks for permission for this one. */
  asksAgain: boolean;
  /** Games that go together with this launcher. */
  others: string[];
  /** Why it cannot be removed. needsSetup: only its entry is left, and that belongs to the whole PC. */
  blocked: (typeof BLOCKED)[number] | null;
}

/** The numbers count only what is not blocked. */
export interface RemovePreview {
  items: PreviewItem[];
  /** All windows that open, those of Steam included. */
  windows: number;
  neededKb: number;
  freeKb: number;
  /** One single question at the start. Without it the app asks itself. */
  asksWindows: boolean;
  /** Windows is asked for a restore point after the backup. */
  restorePoint: boolean;
}

export interface RunItem {
  id: string;
  name: string;
  removal: Removal | null;
  state: ItemState;
  from: string | null;
  to: string | null;
  /** A code such as `running:Notes` or `exit:1603`. */
  note: string | null;
}

/** What the person has to do in the window of someone else. */
export interface Guide {
  vendor: string;
  /** Exact label, only if it is known. */
  button: string | null;
  quiet: boolean;
  /** There is a window that can be brought to the front. */
  window: boolean;
  /** Names of all programs this one window removes. */
  covers: string[];
}

export const LIVE_STEPS = ['preparing', 'downloading', 'installing', 'checking', 'saving', 'point', 'removing'] as const;
/** What happens to the current item right now. Only what was really seen. */
export interface Live {
  step: (typeof LIVE_STEPS)[number];
  doneKb: number;
  /** 0: unknown. */
  totalKb: number;
}

export interface Run {
  id: number;
  kind: RunKind;
  at: string;
  phase: RunPhase;
  items: RunItem[];
  current: number | null;
  guide: Guide | null;
  live: Live | null;
  pausing: boolean;
  restorePoint: (typeof RESTORE_POINTS)[number] | null;
  backup: number | null;
  /** Programs that disappeared without being asked for. */
  alsoGone: string[];
}

/** Names no program and no person. */
export interface ReportInfo {
  version: string;
  windows: string;
  webview: string;
  winget: string | null;
  installed: boolean;
  /** The last lines of the helper. */
  log: string[];
  crash: string | null;
  /** This Janitor can send a report itself. */
  sends: boolean;
}

/** What happens around a run and that no program tells. */
export interface Outside {
  /** Windows waits for an answer, often only blinking in the taskbar. */
  asks: { file: string | null } | null;
  /** Another installation has its turn on this PC. */
  others: boolean;
}

export interface Reading {
  stage: (typeof STAGES)[number];
  done: number;
  total: number;
  milliseconds: number;
}

/** Program ids. */
export interface Traits {
  autostart: string[];
  browsers: string[];
}

/** KB per program id, only what runs. */
export type Memory = Record<string, number>;

export interface Update {
  id: string;
  source: string;
  name: string;
  from: string;
  to: string;
  scope: (typeof SCOPES)[number];
  unknownVersion: boolean;
  /** One question of Windows at the start is enough for all of these. */
  asksOnce: boolean;
  running: string[];
  /** Its id in the program list. */
  program: string | null;
}

export interface CatalogApp {
  id: string;
  name: string;
  group: AppGroup | null;
  publisher: string | null;
  version: string | null;
  /** Installed version, empty if that is unknown. */
  installed: string | null;
  /** Nothing until winget was asked about this app. */
  scope: (typeof SCOPES)[number] | null;
  /** As with the updates. */
  asksOnce: boolean;
  /** What winget does not have. */
  extra: Extra | null;
  /** Its id in the program list, for the picture of an app Janitor has no logo of. */
  program: string | null;
}

/** Does not come from winget but straight from its maker, most from GitHub. */
export interface Extra {
  page: string;
  /** Otherwise this PC lacks something for it, and only its page is left. */
  can: boolean;
  /** Ids in winget of what is missing for it. Janitor can bring them. */
  needs: string[];
  /** Its installer shows a window and wants to be clicked through. */
  window: boolean;
  commands: string[];
}

/** A package manager next to winget, as `app/src/managers.rs` sees it. */
export interface PackageManager {
  key: string;
  /** It is on this PC. */
  there: boolean;
  on: boolean;
  /** How the ids of its packages begin. The two PowerShells are one of them. */
  parts: string[];
  /** Ids of what Janitor installs to have it. */
  gets: string[];
  commands: string[];
  /** The folder it goes to, only where that matters. */
  folder: string | null;
  /** What this PC lacks to work with it. */
  needs: (typeof NEEDS)[number] | null;
}

/** Something a package manager has installed. */
export interface ManagerPackage {
  id: string;
  name: string;
  version: string;
  /** Not from its registry, so nobody knows a newer version. */
  foreign: boolean;
  /** Not the manager itself, for example. */
  canGo: boolean;
}

/** What a package manager found. */
export interface Hit {
  id: string;
  name: string;
  version: string;
  text: string;
  maker: string | null;
  /** How often it was loaded, where somebody counts that. */
  loads: number | null;
  asksOnce: boolean;
}

/** A list of apps that was saved as a file. */
export interface SavedList {
  file: string;
  apps: number;
  /** Names of programs that no manager knows. */
  left: string[];
  /** Keys of managers that did not answer. */
  silent: string[];
  /** Keys of managers that are here but switched off. */
  off: string[];
}

export interface OpenedList {
  apps: CatalogApp[];
  /** Names of entries that Janitor does not know. */
  ignored: string[];
  /** There were commands in the file. Janitor never runs those. */
  commands: boolean;
}

/** A part of the whole catalog. */
export interface Found {
  apps: CatalogApp[];
  /** Also what is not in `apps`. */
  total: number;
}

/** What the vendor says about an app. */
export interface About {
  text: string | null;
  license: string | null;
  homepage: string | null;
}

export interface Junk {
  id: JunkKind;
  kb: number;
  files: number;
  /** Selected at the start. */
  usual: boolean;
  /** Names of open programs whose files stay. */
  open: string[];
}

export interface Device {
  id: string;
  kind: (typeof DEVICES)[number];
  name: string;
  vendor: string;
  version: string;
  date: string | null;
  state: DeviceState;
  /** A version, or a date where Windows Update offers something. */
  latest: string | null;
  /** When the vendor or Windows Update was asked. */
  checked: string | null;
  opens: (typeof OPENS)[number];
}

export interface Cleaned {
  kb: number;
  files: number;
  /** Files in use or not allowed. */
  kept: number;
}

export interface BackupProgram {
  id: string;
  name: string;
  version: string | null;
  hasSettings: boolean;
  restored: boolean;
  installed: boolean;
}

/** Something a removed program left behind. */
export interface Leftover {
  /** Names it when it is cleared. */
  mark: string;
  /** Name of the program. */
  program: string;
  kind: (typeof FIND_KINDS)[number];
  path: string;
  kb: number;
  /** Only `sure` is chosen from the start, `untouched` never can be. */
  group: (typeof FIND_GROUPS)[number];
  /** Codes, see lib/leftovers.svelte.ts. */
  why: string;
  but: string | null;
  /** It belongs to the whole PC. */
  machine: boolean;
}
export interface Leftovers {
  finds: Leftover[];
  /** Names of programs that are only gone after a restart. */
  restart: string[];
  /** Windows asks once if something of the whole PC goes. */
  asksWindows: boolean;
}
/** What the own AI of the person says about one of them. */
export interface Explained {
  mark: string;
  text: string;
}
/** Something that lies where it was, with a code that says why. */
export interface Stayed {
  path: string;
  note: string;
}
/** Something that was cleared away and can come back. `program` is an id. */
export interface Cleared {
  program: string;
  kind: Leftover['kind'];
  path: string;
  kb: number;
}

/** `id` is the `backup` of the run it belongs to. */
export interface Backup {
  id: number;
  at: string;
  sizeKb: number;
  programs: BackupProgram[];
  cleared: Cleared[];
}

export interface Listeners {
  change(change: Change): void;
  icons(icons: IconMessage[]): void;
  /** Windows did not return the programs of these. */
  unreadable(roots: Root[]): void;
  /** The whole run after every change. */
  run(run: Run | null): void;
  outside(outside: Outside): void;
  /** The person wants to close Janitor in the middle of a run. */
  closing(): void;
  /** The list is brought up to date in the background. */
  reading(reading: Reading): void;
  traits(traits: Traits): void;
  /** Every few seconds while it is watched. */
  memory(memory: Memory): void;
}

export interface Bridge {
  start(): Promise<StartData>;
  refresh(): Promise<void>;
  mark(name: 'page' | 'list'): void;
  set<K extends keyof Settings>(key: K, value: Settings[K]): Promise<void>;
  listen(listeners: Listeners): Promise<void>;
  previewRemove(ids: string[]): Promise<RemovePreview>;
  /** Rejects with a code. */
  startRemove(ids: string[]): Promise<void>;
  answer(answer: Answer): Promise<void>;
  /** Ends what can be ended and closes Janitor. */
  leave(): Promise<void>;
  /** The answer to `closing` was no. */
  stay(): Promise<void>;
  /** The run that is going on. */
  run(): Promise<Run | null>;
  /** Asks the program to close. false: it is still open. */
  closeProgram(id: string): Promise<boolean>;
  openFolder(id: string): Promise<void>;
  watchMemory(on: boolean): Promise<void>;
  updates(): Promise<Update[]>;
  /** `shown`: with the window of the installer itself. */
  startUpdate(ids: string[], shown?: boolean): Promise<void>;
  /** The picked apps without asking winget, so without versions. */
  catalogAtOnce(): Promise<CatalogApp[]>;
  /** How many apps there are in all, or 0 as long as nobody knows. */
  catalogSize(): Promise<number>;
  catalog(): Promise<CatalogApp[]>;
  /** The best ones first. */
  searchCatalog(query: string): Promise<Found>;
  /** Everything winget has, by name, a part at a time. */
  browseCatalog(start: number): Promise<Found>;
  /** Asks winget itself for whom it would install these. */
  catalogDetails(ids: string[]): Promise<CatalogApp[]>;
  startInstall(ids: string[], shown?: boolean): Promise<void>;
  /** Nothing if winget does not know it. */
  about(id: string): Promise<About | null>;
  /** The page `about` named, or the one of what does not come from winget. */
  openHomepage(id: string): Promise<void>;
  /** Only looks for files, so it is quick. */
  managers(): Promise<PackageManager[]>;
  /** These four reject with a code. The key is the one of the row. */
  managerPackages(key: string): Promise<ManagerPackage[]>;
  /** Compares what `managerPackages` has read last. */
  managerUpdates(key: string): Promise<Update[]>;
  managerSearch(key: string, query: string): Promise<Hit[]>;
  /** The program to remove if somebody wants to be rid of it, if there is exactly one. */
  managerProgram(key: string): Promise<string | null>;
  /** What Janitor would run. */
  packageCommand(kind: RunKind, id: string): Promise<string | null>;
  /** Some packages are only parts for developers. Null if nobody can say it. */
  packageHasProgram(id: string, version: string): Promise<boolean | null>;
  startUninstall(ids: string[]): Promise<void>;
  /** Without ids everything that is installed. Nothing if the person changed their mind. */
  saveList(ids: string[], name: string): Promise<SavedList | null>;
  /** `text` is what is in the file. */
  openList(text: string): Promise<OpenedList>;
  junk(): Promise<Junk[]>;
  /** These three are refused with `busy` during a run. */
  clean(ids: JunkKind[]): Promise<Cleaned>;
  restoreSettings(backup: number, program: string): Promise<void>;
  deleteBackup(id: number): Promise<void>;
  leftovers(backup: number): Promise<Leftovers>;
  /** Asks the own AI about unclear ones. What it left out is missing. Rejects with a code of AI_TROUBLES. */
  explainLeftovers(backup: number, marks: string[]): Promise<Explained[]>;
  /** Both return what did not work. The marks come from `leftovers`. */
  clearLeftovers(backup: number, marks: string[]): Promise<Stayed[]>;
  restoreLeftovers(backup: number, program: string): Promise<Stayed[]>;
  /** The window of Windows for restore points. */
  openRestore(): Promise<void>;
  /** What was found out last, at once. */
  devices(): Promise<Device[]>;
  /** Asks the vendors, about half a minute. Without `again` an answer of today is enough. */
  checkDevices(again: boolean): Promise<Device[]>;
  openDevice(opens: Device['opens']): Promise<void>;
  history(): Promise<Run[]>;
  backups(): Promise<Backup[]>;
  /** What this PC adds to a report. */
  reportInfo(): Promise<ReportInfo>;
  /** Whether the last Janitor broke. */
  crashed(): Promise<boolean>;
  /** Opens a filled in issue in the browser. When it is too long, `text` is shortened, never `rest`. */
  openReport(title: string, text: string, rest: string): Promise<void>;
  /** Straight to whoever made this Janitor. `picture` is the Base64 of a PNG. Gives the number of the report, or rejects with a code. */
  sendReport(title: string, text: string, rest: string, contact: string, picture: string | null): Promise<string>;
  /** The window as it is drawn right now, as a PNG. */
  capture(): Promise<Blob>;
  copyPicture(picture: Blob): Promise<void>;
  copyText(text: string): Promise<void>;
  /** Saves it as a file and shows it in its folder. */
  showPicture(picture: Blob): Promise<void>;
  /** What Ollama has on this PC. Rejects with a code of AI_TROUBLES. */
  aiModels(): Promise<string[]>;
  aiHasKey(service: AiService): Promise<boolean>;
  /** The key goes this way only, it never comes back. */
  aiSaveKey(service: AiService, key: string): Promise<void>;
  aiDeleteKey(service: AiService): Promise<void>;
  /** Address of the picture. A new revision makes the page load it again. */
  icon(id: string, revision: number): string;
  window: {
    minimize(): void;
    maximize(): void;
    close(): void;
    onMaximized(tell: (maximized: boolean) => void): void;
  };
}

type Check = (value: unknown, path: string) => void;

function fail(path: string): never {
  throw new TypeError(`Unexpected value: ${path || 'start data'}`);
}
const text: Check = (v, path) => typeof v === 'string' || fail(path);
const flag: Check = (v, path) => typeof v === 'boolean' || fail(path);
const number: Check = (v, path) => Number.isFinite(v) || fail(path);
const orNull = (check: Check): Check => (v, path) => v === null || check(v, path);
const oneOf = (allowed: readonly string[]): Check => (v, path) => allowed.includes(v as string) || fail(path);
const list = (check: Check, length?: number): Check => (v, path) => {
  if (!Array.isArray(v) || (length !== undefined && v.length !== length)) fail(path);
  v.forEach((item, i) => check(item, `${path}[${i}]`));
};
const object = (fields: Record<string, Check>): Check => (v, path) => {
  if (typeof v !== 'object' || v === null || Array.isArray(v)) fail(path);
  for (const [key, check] of Object.entries(fields)) check((v as Record<string, unknown>)[key], path ? `${path}.${key}` : key);
};

/** Any keys, all with a value of one kind. */
const record = (check: Check): Check => (v, path) => {
  object({})(v, path);
  for (const [key, value] of Object.entries(v as object)) check(value, `${path}.${key}`);
};

const program = object({
  id: text,
  name: text,
  version: orNull(text),
  publisher: orNull(text),
  sizeKb: orNull(number),
  sizeMeasured: flag,
  installed: orNull(text),
  location: orNull(text),
  command: orNull(text),
  quietCommand: orNull(text),
  iconSource: orNull(text),
  kind: oneOf(KINDS),
  group: oneOf(GROUPS),
  removal: oneOf(REMOVALS),
} satisfies Record<keyof Program, Check>);

const settings = object({
  language: orNull(oneOf(LANGUAGES)),
  brightness: oneOf(BRIGHTNESS),
  color: oneOf(COLORS),
  customColor: text,
  window: orNull(object({ x: number, y: number, width: number, height: number, maximized: flag } satisfies Record<keyof WindowState, Check>)),
  panes: object({ left: number, right: number } satisfies Record<keyof Panes, Check>),
  columns: list(number, 4),
  align: oneOf(ALIGNS),
  sort: object({ field: oneOf(SORT_FIELDS), ascending: flag } satisfies Record<keyof Sort, Check>),
  offUpdates: list(text),
  introSeen: flag,
  installHelp: flag,
  ai: orNull(object({ service: oneOf(AI_SERVICES), model: orNull(text) } satisfies Record<keyof AiChoice, Check>)),
  keepBackups: orNull((v, path) => v === 30 || v === 90 || fail(path)),
  managers: record(flag),
} satisfies Record<keyof Settings, Check>);

const startData = object({
  programs: list(program),
  icons: list(object({ id: text, plate: oneOf(PLATES) })),
  settings,
  displayLanguage: text,
  region: text,
  origin: oneOf(ORIGINS),
} satisfies Record<keyof StartData, Check>);

/** Throws with the name of the first wrong field. */
export function checkStartData(value: unknown): StartData {
  startData(value, '');
  return value as StartData;
}

const removePreview = object({
  items: list(
    object({
      id: text,
      removal: oneOf(REMOVALS),
      settingsKb: orNull(number),
      running: list(text),
      asksAgain: flag,
      others: list(text),
      blocked: orNull(oneOf(BLOCKED)),
    } satisfies Record<keyof PreviewItem, Check>),
  ),
  windows: number,
  neededKb: number,
  freeKb: number,
  asksWindows: flag,
  restorePoint: flag,
} satisfies Record<keyof RemovePreview, Check>);

const outside = object({ asks: orNull(object({ file: orNull(text) })), others: flag } satisfies Record<keyof Outside, Check>);
export function checkOutside(value: unknown): Outside {
  outside(value, 'outside');
  return value as Outside;
}

const run = object({
  id: number,
  kind: oneOf(RUN_KINDS),
  at: text,
  phase: oneOf(RUN_PHASES),
  items: list(
    object({
      id: text,
      name: text,
      removal: orNull(oneOf(REMOVALS)),
      state: oneOf(ITEM_STATES),
      from: orNull(text),
      to: orNull(text),
      note: orNull(text),
    } satisfies Record<keyof RunItem, Check>),
  ),
  current: orNull(number),
  guide: orNull(object({ vendor: text, button: orNull(text), quiet: flag, window: flag, covers: list(text) } satisfies Record<keyof Guide, Check>)),
  live: orNull(object({ step: oneOf(LIVE_STEPS), doneKb: number, totalKb: number } satisfies Record<keyof Live, Check>)),
  pausing: flag,
  restorePoint: orNull(oneOf(RESTORE_POINTS)),
  backup: orNull(number),
  alsoGone: list(text),
} satisfies Record<keyof Run, Check>);

export function checkRemovePreview(value: unknown): RemovePreview {
  removePreview(value, 'preview');
  return value as RemovePreview;
}

export function checkRun(value: unknown): Run | null {
  orNull(run)(value, 'run');
  return value as Run | null;
}

const reading = object({ stage: oneOf(STAGES), done: number, total: number, milliseconds: number } satisfies Record<keyof Reading, Check>);
const traits = object({ autostart: list(text), browsers: list(text) } satisfies Record<keyof Traits, Check>);
const memory = record(number);
const updates = list(
  object({
    id: text,
    source: text,
    name: text,
    from: text,
    to: text,
    scope: oneOf(SCOPES),
    unknownVersion: flag,
    asksOnce: flag,
    running: list(text),
    program: orNull(text),
  } satisfies Record<keyof Update, Check>),
);
const catalog = list(
  object({
    id: text,
    name: text,
    group: orNull(oneOf(APP_GROUPS)),
    publisher: orNull(text),
    version: orNull(text),
    installed: orNull(text),
    scope: orNull(oneOf(SCOPES)),
    asksOnce: flag,
    extra: orNull(object({ page: text, can: flag, needs: list(text), window: flag, commands: list(text) } satisfies Record<keyof Extra, Check>)),
    program: orNull(text),
  } satisfies Record<keyof CatalogApp, Check>),
);
const managers = list(
  object({ key: text, there: flag, on: flag, parts: list(text), gets: list(text), commands: list(text), folder: orNull(text), needs: orNull(oneOf(NEEDS)) } satisfies Record<keyof PackageManager, Check>),
);
const packages = list(object({ id: text, name: text, version: text, foreign: flag, canGo: flag } satisfies Record<keyof ManagerPackage, Check>));
const hits = list(object({ id: text, name: text, version: text, text, maker: orNull(text), loads: orNull(number), asksOnce: flag } satisfies Record<keyof Hit, Check>));
const savedList = object({ file: text, apps: number, left: list(text), silent: list(text), off: list(text) } satisfies Record<keyof SavedList, Check>);
const openedList = object({ apps: catalog, ignored: list(text), commands: flag } satisfies Record<keyof OpenedList, Check>);
const junk = list(object({ id: oneOf(JUNK), kb: number, files: number, usual: flag, open: list(text) } satisfies Record<keyof Junk, Check>));
const devices = list(
  object({
    id: text,
    kind: oneOf(DEVICES),
    name: text,
    vendor: text,
    version: text,
    date: orNull(text),
    state: oneOf(DEVICE_STATES),
    latest: orNull(text),
    checked: orNull(text),
    opens: oneOf(OPENS),
  } satisfies Record<keyof Device, Check>),
);
const reportInfo = object({ version: text, windows: text, webview: text, winget: orNull(text), installed: flag, log: list(text), crash: orNull(text), sends: flag } satisfies Record<keyof ReportInfo, Check>);
const cleaned = object({ kb: number, files: number, kept: number } satisfies Record<keyof Cleaned, Check>);
const findKind = oneOf(FIND_KINDS);
const leftovers = object({
  finds: list(object({ mark: text, program: text, kind: findKind, path: text, kb: number, group: oneOf(FIND_GROUPS), why: text, but: orNull(text), machine: flag } satisfies Record<keyof Leftover, Check>)),
  restart: list(text),
  asksWindows: flag,
} satisfies Record<keyof Leftovers, Check>);
const stayed = list(object({ path: text, note: text } satisfies Record<keyof Stayed, Check>));
const backups = list(
  object({
    id: number,
    at: text,
    sizeKb: number,
    programs: list(
      object({ id: text, name: text, version: orNull(text), hasSettings: flag, restored: flag, installed: flag } satisfies Record<keyof BackupProgram, Check>),
    ),
    cleared: list(object({ program: text, kind: findKind, path: text, kb: number } satisfies Record<keyof Cleared, Check>)),
  } satisfies Record<keyof Backup, Check>),
);

const checked =
  <T>(check: Check, name: string) =>
  (value: unknown): T => {
    check(value, name);
    return value as T;
  };
export const checkReading = checked<Reading>(reading, 'reading');
export const checkTraits = checked<Traits>(traits, 'traits');
export const checkMemory = checked<Memory>(memory, 'memory');
export const checkUpdates = checked<Update[]>(updates, 'updates');
export const checkCatalog = checked<CatalogApp[]>(catalog, 'catalog');
export const checkFound = checked<Found>(object({ apps: catalog, total: number } satisfies Record<keyof Found, Check>), 'found');
export const checkAbout = checked<About | null>(orNull(object({ text: orNull(text), license: orNull(text), homepage: orNull(text) } satisfies Record<keyof About, Check>)), 'about');
export const checkManagers = checked<PackageManager[]>(managers, 'managers');
export const checkPackages = checked<ManagerPackage[]>(packages, 'packages');
export const checkHits = checked<Hit[]>(hits, 'hits');
export const checkSaved = checked<SavedList | null>(orNull(savedList), 'saved');
export const checkOpened = checked<OpenedList>(openedList, 'opened');
export const checkMaybe = checked<string | null>(orNull(text), 'text');
export const checkYesNo = checked<boolean | null>(orNull(flag), 'flag');
export const checkModels = checked<string[]>(list(text), 'models');
export const checkJunk = checked<Junk[]>(junk, 'junk');
export const checkDeviceList = checked<Device[]>(devices, 'devices');
export const checkCleaned = checked<Cleaned>(cleaned, 'cleaned');
export const checkLeftovers = checked<Leftovers>(leftovers, 'leftovers');
export const checkExplained = checked<Explained[]>(list(object({ mark: text, text } satisfies Record<keyof Explained, Check>)), 'explained');
export const checkStayed = checked<Stayed[]>(stayed, 'stayed');
export const checkBackups = checked<Backup[]>(backups, 'backups');
export const checkHistory = checked<Run[]>(list(run), 'history');
export const checkReportInfo = checked<ReportInfo>(reportInfo, 'reportInfo');
export const checkNumber = checked<string>(text, 'number');
