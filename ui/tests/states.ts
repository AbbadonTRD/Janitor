import type { Page } from '@playwright/test';
import type { Fixture } from '../src/bridge/fixture.ts';
import type { CatalogApp } from '../src/bridge/types.ts';
import rules from '../../rules/apps.json' with { type: 'json' };
import extras from '../../rules/extras.json' with { type: 'json' };
import { send } from './helpers';
import { runItem, sample, sampleHit, sampleManager, samplePackage, sampleJunk, sampleRun, sampleUpdate, sampleBackup, sampleDevice, sampleFind, savedProgram } from './samples';

const kb = 1024;
export const programs = [
  sample('hkcu:alpha', { name: 'Alpha', sizeKb: 900 * kb, location: 'C:\\Alpha' }),
  sample('hkcu:notes', { name: 'Notes of the Whole Team', removal: 'silent', sizeKb: 300 * kb }),
  sample('hkcu:runtime', { name: 'Runtime', group: 'runtimes', sizeKb: null, removal: 'silent' }),
  sample('hkcu:game', { name: 'Space Farm', group: 'games', removal: 'steam', sizeKb: 4000 * kb }),
  sample('hkcu:entry', { name: 'Entry', removal: 'entryOnly' }),
  sample('hkcu:drive', { name: 'Drive', removal: 'driveMissing', location: 'E:\\D' }),
  // Three digits next to the first entry on the left.
  ...Array.from({ length: 130 }, (_, i) => sample(`hkcu:tool${i}`, { name: `Tool ${i}`, sizeKb: (130 - i) * kb, removal: 'silent' })),
];

/** What does not come from winget, on a PC with Claude Code. */
export const fromGithub: CatalogApp[] = extras.extras.map((a) => ({
  id: a.id,
  name: a.name,
  group: a.group as CatalogApp['group'],
  publisher: a.maker,
  version: null,
  installed: null,
  scope: 'user',
  asksOnce: false,
  extra: { page: a.page, can: !['page', 'site'].includes(a.way), needs: [], window: a.way === 'setup', commands: ['page', 'site'].includes(a.way) ? [] : a.plugin ? [`claude plugin marketplace add ${a.market}`, `claude plugin install ${a.plugin}`] : [a.url ? `# ${a.url}` : `# ${a.page}/releases/latest`] },
  program: null,
}));
const fromWinget: CatalogApp[] = rules.apps.map((a) => ({
  id: a.id,
  name: a.name,
  group: a.group as CatalogApp['group'],
  publisher: 'Maker',
  version: '1.2.3',
  installed: ['Valve.Steam', 'Git.Git'].includes(a.id) ? '1' : null,
  scope: ['Mozilla.Firefox', 'VideoLAN.VLC'].includes(a.id) ? 'machine' : 'unknown',
  asksOnce: ['Mozilla.Firefox', 'VideoLAN.VLC'].includes(a.id),
  extra: null,
  program: null,
}));
export const catalog: CatalogApp[] = [...fromWinget, ...fromGithub];

const items = [
  runItem('Alpha', { state: 'done' }),
  runItem('Notes', { state: 'running' }),
  runItem('Space Farm', { removal: 'steam' }),
];
const steam = { vendor: 'Steam', button: 'Uninstall', quiet: false, window: true, covers: [] };
const everyNote = ['running:Notes', 'exit:1603', 'hash', 'busy', 'space', 'noEffect', 'reinstall', 'stopped', 'locked', 'needsOther', 'installer', 'installer:Riot Client, North Wind Audio Studio, ollama', 'inUse', 'inUse:Riot Client, North Wind Audio Studio, ollama', 'memory', 'forbidden', 'notForThisPc', 'goesOn', 'winget:8A150011', 'locked:C:\\Program Files\\North Wind Audio\\SoundPanelServiceHost.dll', 'interrupted', 'driveMissing', 'needsSetup', 'installerBusy', 'unreadable', 'changed', 'noCommand', 'denied', 'ended', 'start:80070005', 'noUninstaller', 'source', 'github', 'moon:7'];

export const pick = async (page: Page, ...names: string[]) => {
  for (const name of names) await page.locator('.rows .line', { hasText: name }).first().click();
};

const section = (page: Page, name: RegExp) => page.locator('#sections .pages button', { hasText: name });
const UPDATES = /Updates|Mises|Aggiorna/;
const DONE = { stage: 'done', done: 0, total: 0, milliseconds: 900 } as const;
const updates = [
  sampleUpdate('Alpha', { program: 'hkcu:alpha', running: ['Alpha'] }),
  sampleUpdate('Notes of the Whole Team', { from: '2024.11.3.1801', to: '2024.12.0.2210' }),
  ...Array.from({ length: 12 }, (_, i) => sampleUpdate(`Tool ${i}`)),
  sampleUpdate('Sound Panel', { unknownVersion: true, from: 'Unknown' }),
  sampleUpdate('Paint Box', { unknownVersion: true, from: 'Unknown' }),
];
const toUpdates = async (page: Page) => {
  await send(page, 'reading', DONE);
  await section(page, UPDATES).click();
};
const INSTALL = /Apps installieren|Install|Installa/;
const SPACE = /Platz|space|Libérer|Libera/;
const junk = [
  sampleJunk('temp', { kb: 1900 * kb }),
  sampleJunk('browserCaches', { kb: 1100 * kb, open: ['North Wind Browser', 'Webber'] }),
  sampleJunk('updaters'),
  sampleJunk('crashes', { kb: 20 }),
  sampleJunk('shaders'),
  sampleJunk('bin', { kb: 8000 * kb }),
];
const toSpace = async (page: Page) => {
  await section(page, SPACE).click();
  await page.locator('.entry, .empty .button').first().waitFor();
};
const clean = async (page: Page) => {
  await toSpace(page);
  await page.locator(MAIN).click();
  await page.locator('#right [role="group"]').waitFor();
};
const cleanNow = async (page: Page) => {
  await clean(page);
  await page.locator(MAIN).click();
};
const DEVICES = /prüfen|Check|Vérifier|Controlla/;
const devices = [
  sampleDevice('North Wind Graphics 9000', { state: 'new', latest: '26.1.2' }),
  sampleDevice('North Wind Graphics inside'),
  sampleDevice('Old Card', { state: 'notFound', checked: null }),
  sampleDevice('Blue Card', { state: 'askVendor', opens: 'intel', checked: null }),
  sampleDevice('Board X', { kind: 'chipset', state: 'couldNotCheck', opens: 'amdInstallManager' }),
  sampleDevice('Fast Network Adapter with a Rather Long Name', { kind: 'network', state: 'new', latest: '2026-11-02', opens: 'windowsUpdate' }),
  sampleDevice('Sound Chip', { kind: 'sound', state: 'nothingNewer', opens: 'windowsUpdate' }),
  sampleDevice('Sound Card', { kind: 'sound', state: 'notChecked', opens: 'windowsUpdate', checked: null }),
];
const toDevices = async (page: Page) => {
  await section(page, DEVICES).click();
  await page.locator('.entry, .empty .button').first().waitFor();
};
const introStop = async (page: Page, stop: number) => {
  await page.locator('.intro .card').waitFor();
  for (let i = 0; i < stop; i++) await page.locator('.intro .button.main').click();
};
const HISTORY = /Verlauf|History|Historique|Cronologia/;
const past = [
  sampleRun({
    id: 3,
    at: '2026-12-22T19:41:00',
    phase: 'done',
    current: null,
    items: [runItem('Alpha', { state: 'done' }), runItem('Notes of the Whole Team', { state: 'done' }), runItem('Sound Panel', { state: 'done' }), runItem('Paint Box', { state: 'failed', note: 'exit:1603' })],
    backup: 3,
    restorePoint: 'made',
    alsoGone: ['Space Farm'],
  }),
  sampleRun({ id: 2, kind: 'update', at: '2026-12-14T08:12:00', phase: 'done', current: null, backup: null, items: [runItem('Webber', { state: 'done', from: '5.1', to: '5.2' }), runItem('Tool 5', { state: 'failed', note: 'offline' })] }),
  sampleRun({ id: 1, kind: 'install', at: '2026-11-30T21:03:00', phase: 'done', current: null, backup: null, items: [runItem('Webber', { state: 'done' })] }),
];
const saved = [savedProgram('Alpha'), savedProgram('Notes of the Whole Team', { installed: false }), savedProgram('Sound Panel', { restored: true })];
const cleared = [
  { program: 'hkcu:sound panel', kind: 'folder' as const, path: 'C:\\Program Files\\Sound Panel', kb: 12 * kb },
  { program: 'hkcu:sound panel', kind: 'key' as const, path: 'HKCU\\Software\\Sound Panel', kb: 1 },
];
const historyFixture: Fixture = { history: past, backups: [sampleBackup({ id: 3, at: past[0]!.at, programs: saved, cleared })] };
const finds = [
  sampleFind('C:\\Program Files\\North Wind Audio\\Sound Panel', { machine: true, kb: 140 * kb }),
  sampleFind('C:\\Users\\Sample\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Sound Panel.lnk', { kind: 'shortcut', kb: 1, why: 'starts:SoundPanelServiceHost.exe' }),
  sampleFind('HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run\\Sound Panel', { kind: 'autostart', kb: 0, why: 'starts:SoundPanelServiceHost.exe', machine: true }),
  sampleFind('C:\\Users\\Sample\\AppData\\Roaming\\Sound Panel', { group: 'settings', why: 'name', kb: 90 }),
  sampleFind('HKCU\\Software\\North Wind Audio\\Sound Panel', { kind: 'key', group: 'settings', why: 'name', kb: 0 }),
  sampleFind('C:\\ProgramData\\North Wind Audio', { group: 'unclear', why: 'similar', but: 'vendor:North Wind Audio', kb: 3 * kb }),
  sampleFind('D:\\Recordings\\Sound Panel', { group: 'untouched', why: 'home', but: 'personal:first song.wav', kb: 900 * kb }),
];
const leftovers = { finds, asksWindows: true };
const gone = sampleRun({ phase: 'done', current: null, items: [runItem('Sound Panel', { state: 'done' })] });
const goneMore = sampleRun({ phase: 'done', current: null, items: [runItem('Sound Panel', { state: 'done' }), runItem('Paint Box', { state: 'failed', note: 'exit:1603' })] });
const everyCode = ['home', 'named', 'installer', 'installerFolder', 'starts:a.exe', 'name', 'similar'];
const everyBut = ['other:notes.txt', 'personal:cat.jpg', 'link:way', 'vendor:Maker', 'common', 'shared:Paint Box', 'unreadable', 'rights'];
const everyStay = ['gone', 'taken', 'link:way', 'refused', 'stillThere', 'notInstalled', 'noBackup', 'noSettings', 'otherDrive', 'halfway:C:\\Users\\Sample\\AppData\\Local\\Old', 'denied', 'needsSetup', 'changed', 'locked:tool.exe'];
const toHistory = async (page: Page) => {
  await section(page, HISTORY).click();
  await page.locator('.entry, .empty .button').first().waitFor();
};
const REPORT = /Problem melden|Report a problem|Signaler un problème|Segnala un problema/;
const toReport = async (page: Page) => {
  await page.locator('#sections .last').getByRole('button', { name: REPORT }).click();
  await page.locator('.report pre').waitFor();
};
const written = async (page: Page) => {
  await toReport(page);
  await page.locator('.report textarea').fill('The list stays empty.');
};
const photographed = async (page: Page) => {
  await written(page);
  await page.locator('.report .buttons .button').first().click();
  await page.locator('#aim .button.main').click();
  await page.locator('.crop .frame').waitFor();
};
const cropped = async (page: Page) => {
  await photographed(page);
  await page.locator(MAIN).click();
  await page.locator('.report img').waitFor();
};
const packages = [runItem('Alpha', { state: 'done' }), runItem('Notes', { state: 'running' }), runItem('Tool 5')];
const packageNotes = ['inUse', 'installerBusy', 'refusesAdministrator', 'cancelled', 'noEffect', 'restartFirst', 'notChecked', 'winget:8a150011'];

const MAIN = '#right .button.main';
const ready = (page: Page) => page.locator(`${MAIN}:not([aria-disabled])`).waitFor();

/** Everything the right column can show, and how to get there. */
const toSettings = (page: Page) => page.locator('#sections .last button').last().click();
/** One has a name like a path, so it is wider than small windows. */
export const MODELS = ['large:12b', 'small:4b', 'hub.example/SomebodyElse/Large-12B-Instruct-Somebody-Balanced:Q4_K_M'];

/** A PC with some package managers, in the order Rust sends them. */
const on = (key: string) => sampleManager(key, { there: true, on: true });
export const managers = [
  on('store'),
  sampleManager('scoop', { gets: ['scoop:scoop'], commands: ['powershell -NoProfile -File install.ps1'], folder: 'C:\\Users\\You\\scoop' }),
  sampleManager('choco', { gets: ['Chocolatey.Chocolatey'], commands: ['winget install --exact --id Chocolatey.Chocolatey --source winget --silent'] }),
  on('npm'),
  sampleManager('pnpm', { gets: ['OpenJS.NodeJS.LTS', 'pnpm.pnpm'], commands: ['winget install --exact --id OpenJS.NodeJS.LTS', 'winget install --exact --id pnpm.pnpm'] }),
  sampleManager('bun', { gets: ['Oven-sh.Bun'], commands: ['winget install --exact --id Oven-sh.Bun'] }),
  on('pip'),
  on('uv'),
  sampleManager('dotnet', { there: true }),
  { ...on('cargo'), needs: 'linker' as const },
  { ...on('powershell'), parts: ['ps5', 'ps7'] },
  ...['brew', 'snap', 'apt'].map((key) => sampleManager(key, { gets: ['wsl:Ubuntu'], commands: ['wsl --install --no-launch Ubuntu'], needs: 'linux' })),
];
export const managed = {
  managers,
  packages: {
    npm: [samplePackage('npm:npm', { canGo: false }), ...['cowsay', 'eslint', 'typescript', '@angular/cli'].map((n) => samplePackage(`npm:${n}`))],
    pip: [samplePackage('pip:requests', { name: 'requests' }), samplePackage('pip:numpy')],
    uv: [samplePackage('uv:ruff')],
    cargo: [samplePackage('cargo:ripgrep')],
    powershell: [samplePackage('ps7:Pester')],
  },
  managerUpdates: {
    npm: [sampleUpdate('eslint', { id: 'npm:eslint', source: 'npm', program: null, scope: 'user' })],
    pip: [sampleUpdate('numpy', { id: 'pip:numpy', source: 'pip', program: null, scope: 'user' })],
  },
  managerProgram: { npm: 'hkcu:tool0' },
} satisfies Fixture;
const toManagers = async (page: Page, key?: string) => {
  await page.locator('#sections .pages button').nth(2).click();
  await page.locator('.manager').first().waitFor();
  if (key) await page.locator(`.manager[data-key="${key}"] .choose`).click();
};
const toPackages = async (page: Page, ...ids: string[]) => {
  // Janitor only looks for them once the list of programs is read.
  await send(page, 'reading', DONE);
  // Below all programs and their four groups, once there are some.
  await page.locator('#sections > button').nth(5).click();
  for (const id of ids) await page.locator(`.line[data-id="${id}"]`).click();
};

const inList = (id: string, name: string, more: Partial<CatalogApp> = {}): CatalogApp => ({ id, name, group: null, publisher: null, version: '1.12.4', installed: null, scope: 'user', asksOnce: false, extra: null, program: null, ...more });
const listed: Fixture = {
  catalog,
  managers,
  opened: {
    apps: [
      inList('Mozilla.Firefox', 'Mozilla Firefox', { version: '147.0', scope: 'machine', asksOnce: true }),
      inList('Obsidian.Obsidian', 'Obsidian'),
      inList('Discord.Discord', 'Discord', { version: '1.0.9211', installed: '1.0.9211' }),
      inList('Unknown.Editor', 'Editor for Notes of the Whole Team and its Friends', { version: '2024.12.0.2210' }),
      inList('scoop:hexyl', 'hexyl', { version: '0.17.0' }),
      inList('npm:typescript', 'typescript', { version: '6.0.1' }),
      inList('brew:wget', 'wget', { version: '1.25' }),
    ],
  },
};
const toMarket = (page: Page) => section(page, INSTALL).click();
/** Picks an entry of the menu for lists. */
async function files(page: Page, at: number) {
  await toMarket(page);
  await page.locator('.market .bar > .button').click();
  await page.locator('[role="menuitem"]').nth(at).click();
}
async function openList(page: Page, until = '.table .rows > *') {
  const chooser = page.waitForEvent('filechooser');
  await files(page, 0);
  await (await chooser).setFiles({ name: 'my-apps.ubundle', mimeType: 'application/json', buffer: Buffer.from('{}') });
  await page.locator(until).first().waitFor();
}
async function saveList(page: Page) {
  await files(page, 1);
  await page.locator('#right .do .button').waitFor();
}

export const STATES: Record<string, { fixture?: Fixture; go?(page: Page): Promise<void> }> = {
  nothing: {},
  one: { go: async (page) => (await pick(page, 'Alpha'), ready(page)) },
  oneLong: {
    fixture: { programs: [{ ...programs[2]!, id: 'hkcu:long', name: 'Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.44.35211' }, ...programs] },
    go: async (page) => (await pick(page, 'Microsoft Visual C++ 2015'), ready(page)),
  },
  preview: {
    fixture: {
      preview: {
        items: { 'hkcu:alpha': { running: ['alpha.exe'], asksAgain: true }, 'hkcu:notes': { settingsKb: 33 * kb }, 'hkcu:runtime': { settingsKb: null } },
      },
    },
    go: async (page) => {
      await pick(page, 'Alpha', 'Notes', 'Runtime', 'Space Farm');
      await ready(page);
    },
  },
  blocked: {
    fixture: { preview: { items: { 'hkcu:alpha': { blocked: 'needsSetup' }, 'hkcu:game': { others: ['Moon Race', 'Tiny Town'] } }, neededKb: 9000 * kb, freeKb: 10 * kb } },
    go: async (page) => {
      await pick(page, 'Alpha', 'Space Farm');
      await ready(page);
    },
  },
  // Its uninstaller is missing, and another program needs the one below.
  hangs: {
    fixture: { programs: [sample('hkcu:setup', { name: 'Harbour Studio Installer' }), sample('hkcu:bare', { name: 'Old Reader', removal: 'noUninstaller' }), ...programs], preview: { items: { 'hkcu:setup': { others: ['Harbour Studio Build Tools'] } } } },
    go: async (page) => {
      await pick(page, 'Harbour Studio Installer', 'Old Reader');
      await ready(page);
    },
  },
  byHand: { fixture: { run: sampleRun({ items: [runItem('Alpha', { state: 'stillThere', note: 'byHand:exit:1603' })], current: 0 }) } },
  followByHand: { fixture: { run: sampleRun({ items: [runItem('Alpha', { state: 'running', note: 'byHand' })], current: 0, guide: { ...steam, vendor: 'Alpha', button: null, covers: ['Alpha'] } }) } },
  allBlocked: {
    fixture: { preview: { items: { 'hkcu:alpha': { blocked: 'needsSetup' } } } },
    go: async (page) => {
      await pick(page, 'Alpha');
      await page.locator('#right .body .notice').waitFor();
    },
  },
  failedPreview: {
    fixture: { fail: { preview: 'broken' } },
    go: async (page) => {
      await pick(page, 'Alpha');
      await page.getByRole('alert').waitFor();
    },
  },
  confirm: {
    fixture: { preview: { asksWindows: false } },
    go: async (page) => {
      await pick(page, 'Alpha', 'Notes');
      await ready(page);
      await page.locator(MAIN).click();
      await page.locator('#right [role="group"]').waitFor();
    },
  },
  consent: { fixture: { run: sampleRun({ phase: 'consent', current: null }) } },
  backup: { fixture: { run: sampleRun({ phase: 'backup', current: null, items: items.map((i) => ({ ...i, state: 'waiting' })) }) } },
  askNoPoint: { fixture: { run: sampleRun({ phase: 'askNoPoint', current: null }) } },
  working: { fixture: { run: sampleRun({ items, current: 1 }) } },
  guide: {
    fixture: { run: sampleRun({ items: [items[0]!, runItem('Notes', { state: 'done' }), runItem('Space Farm', { state: 'running' }), runItem('Tool 5')], current: 2, guide: steam }) },
  },
  follow: { fixture: { run: sampleRun({ items, current: 1, guide: { ...steam, vendor: 'North Wind Audio', button: null, covers: ['Notes', 'Sound Panel'] } }) } },
  quiet: { fixture: { run: sampleRun({ items, current: 1, guide: { ...steam, vendor: 'Notes', button: null, quiet: true } }) } },
  stillThere: { fixture: { run: sampleRun({ items: items.map((i) => (i.state === 'running' ? { ...i, state: 'stillThere' as const, note: 'exit:2' } : i)), current: 1 }) } },
  denied: { fixture: { run: sampleRun({ phase: 'denied', current: null }) } },
  nothingSaved: { fixture: { run: sampleRun({ phase: 'nothingSaved', current: null, items: [runItem('Alpha', { state: 'notSaved', note: 'space' })] }) } },
  done: {
    fixture: {
      run: sampleRun({
        phase: 'done',
        current: null,
        items: [
          runItem('Alpha', { state: 'done' }),
          runItem('Notes', { state: 'restart' }),
          runItem('Paint Box', { state: 'notSaved', note: 'running:Paint Box' }),
          runItem('Sound Panel', { state: 'failed', note: 'exit:1603' }),
          runItem('Tool 5', { state: 'skipped', note: 'stopped' }),
        ],
        alsoGone: ['Space Farm'],
      }),
    },
  },
  everyNote: { fixture: { run: sampleRun({ phase: 'done', current: null, items: everyNote.map((note, i) => runItem(`Part ${i}`, { state: 'failed', note })) }) } },
  menu: {
    go: async (page) => {
      await pick(page, 'Alpha', 'Notes');
      await page.locator('.rows .line', { hasText: 'Alpha' }).click({ button: 'right' });
      await page.getByRole('menu').waitFor();
    },
  },
  menuOnMissingDrive: {
    go: async (page) => {
      await page.locator('.rows .line', { hasText: 'Drive' }).click({ button: 'right', force: true });
      await page.getByRole('menu').waitFor();
    },
  },
  reading: {
    go: async (page) => {
      await send(page, 'reading', { stage: 'sizes', done: 12, total: 40, milliseconds: 500 });
      await page.getByRole('progressbar').waitFor();
    },
  },
  filters: {
    fixture: { programs: [...programs, sample('hkcu:shop', { name: 'Shop', kind: 'store' })] },
    go: async (page) => {
      await send(page, 'traits', { autostart: ['hkcu:alpha', 'hkcu:notes'], browsers: ['hkcu:alpha'] });
      await send(page, 'memory', { 'hkcu:alpha': 412 * kb, 'hkcu:notes': 1500 * kb });
      await send(page, 'reading', DONE);
      await page.locator('.filters button').first().click();
    },
  },
  updates: { fixture: { updates, settings: { offUpdates: ['Sample.Tool 3'] } }, go: toUpdates },
  updatesMixed: { fixture: { updates, ...managed, silent: { uv: 'slow' } }, go: toUpdates },
  updatesNone: { fixture: { updates: [] }, go: toUpdates },
  updatesLoading: { fixture: { stuck: ['updates'] }, go: toUpdates },
  updatesFailed: { fixture: { fail: { updates: 'offline' } }, go: toUpdates },
  updating: { fixture: { run: sampleRun({ kind: 'update', items: packages, current: 1 }), updates }, go: toUpdates },
  market: {
    fixture: { catalog },
    go: async (page) => {
      await section(page, INSTALL).click();
      await page.locator('.sets button').nth(1).click();
    },
  },
  marketPlaces: {
    fixture: { ...managed, catalog, managerHits: { npm: ['ripgrep', 'ripgrep-node', '@vscode/ripgrep'].map((n) => sampleHit(`npm:${n}`)), cargo: [sampleHit('cargo:ripgrep')], store: [sampleHit('store:9NBLGGH4NNS1', { name: 'Grep for Windows' })] }, managers: managers.map((m) => (m.key === 'pnpm' ? on('pnpm') : m)) },
    go: async (page) => {
      await send(page, 'reading', DONE);
      await page.locator('#sections > button').nth(5).waitFor();
      await section(page, INSTALL).click();
      await page.keyboard.type('ripgrep');
      await page.locator('.tiles [data-id="npm:ripgrep"]').click();
      await page.locator('.tiles [data-id="cargo:ripgrep"]').waitFor();
    },
  },
  menuLists: {
    fixture: { catalog },
    go: async (page) => {
      await toMarket(page);
      await page.locator('.market .bar > .button').click();
      await page.locator('[role="menu"]').waitFor();
    },
  },
  appList: { fixture: listed, go: (page) => openList(page) },
  appListLeft: {
    fixture: { ...listed, opened: { ...listed.opened, ignored: ['Some Strange Program', 'Another One'], commands: true } },
    go: async (page) => {
      await openList(page);
      await page.locator('.line input').first().click();
    },
  },
  appListEmpty: { fixture: { ...listed, opened: { apps: [] } }, go: (page) => openList(page) },
  appListWrong: { fixture: { ...listed, fail: { openList: 'notAList' } }, go: (page) => openList(page, '#right [role="alert"]') },
  appListSaved: { fixture: { catalog, saved: { file: 'My apps.ubundle', apps: 48, left: ['Old Tool', 'Printer Studio', 'Some Launcher'], silent: ['npm'], off: ['choco'] } }, go: (page) => saveList(page) },
  marketFound: {
    fixture: { catalog, found: [{ id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: 'Fire Works', version: '3', installed: '3', scope: 'unknown', asksOnce: false, extra: null, program: null }] },
    go: async (page) => {
      await section(page, INSTALL).click();
      await page.keyboard.type('fire');
      await page.locator('.tiles [data-id="Fire.Tool"]').waitFor();
    },
  },
  installed: { fixture: { run: sampleRun({ kind: 'install', phase: 'done', current: null, items: [runItem('Alpha', { state: 'done' })] }) } },
  // Windows asks behind everything else, and the person hears about it.
  asksWindows: { fixture: { run: sampleRun({ kind: 'update', items: packages, current: 1 }), updates }, go: (page) => send(page, 'outside', { asks: { file: 'space-farm-4.4.3-setup.exe' }, others: false }) },
  asksHelper: { fixture: { run: sampleRun({ kind: 'install', phase: 'consent', items: packages, current: null }) }, go: (page) => send(page, 'outside', { asks: { file: 'janitor-helper.exe' }, others: false }) },
  others: { fixture: { run: sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running' })] }), updates }, go: (page) => send(page, 'outside', { asks: null, others: true }) },
  sure: { fixture: { run: sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running' })], live: { step: 'installing', doneKb: 9, totalKb: 9 } }) }, go: (page) => page.locator('#right .buttons .button').last().click() },
  closing: { fixture: { run: sampleRun({ kind: 'update', items: packages, current: 1 }) }, go: (page) => send(page, 'closing', undefined) },
  // The run at the bottom while the person chooses something else, with one more waiting.
  strip: {
    fixture: { run: sampleRun({ kind: 'update', items: packages, current: 1, live: { step: 'downloading', doneKb: 5325, totalKb: 9523 } }), updates },
    go: async (page) => {
      await toUpdates(page);
      await page.locator('#right .do .button.main').click();
      await page.locator('#sections button', { hasText: /History|Verlauf|Historique|Cronologia/ }).click();
    },
  },
  waiting: {
    fixture: { run: sampleRun({ kind: 'update', items: packages, current: 1 }), updates },
    go: async (page) => {
      await STATES.strip!.go!(page);
      await page.locator('#strip .button').click();
    },
  },
  stripOver: {
    fixture: { run: sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running' })] }) },
    go: async (page) => {
      await page.locator('.rows .line', { hasText: 'Notes' }).click();
      await send(page, 'run', sampleRun({ kind: 'update', phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'needsOther' })] }));
    },
  },
  needsOther: { fixture: { run: sampleRun({ kind: 'update', phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'needsOther' })] }), updates } },
  // One of them did not want to close, so its reason is another one by now.
  stillOpen: {
    fixture: {
      closes: false,
      run: sampleRun({ kind: 'update', phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'open:8A150006' }), runItem('Beta', { state: 'failed', note: 'oldGone' })] }),
      updates: [sampleUpdate('Alpha', { id: 'hkcu:alpha', program: 'hkcu:alpha' }), sampleUpdate('Beta', { id: 'hkcu:beta', program: 'hkcu:beta' })],
    },
    go: async (page) => {
      await send(page, 'reading', DONE);
      await page.locator('#right .run .link').first().waitFor();
    },
  },
  // Every way out at once, with the longest reason.
  waysOut: {
    fixture: {
      run: sampleRun({ kind: 'update', phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'installer:Riot Client, North Wind Audio Studio, ollama' }), runItem('Beta', { state: 'failed', note: 'reinstall' })] }),
      updates: [sampleUpdate('Alpha', { id: 'hkcu:alpha', program: 'hkcu:alpha' }), sampleUpdate('Beta', { id: 'hkcu:beta', program: 'hkcu:beta' })],
    },
    go: async (page) => {
      await send(page, 'reading', DONE);
      await page.locator('#right .run .link').nth(1).waitFor();
    },
  },
  makingRoom: { fixture: { run: sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running', note: 'freeing' }), runItem('Beta', { state: 'waiting' })], current: 0 }) } },
  downloading: { fixture: { run: sampleRun({ kind: 'install', items: [runItem('Alpha', { state: 'running' })], live: { step: 'downloading', doneKb: 5325, totalKb: 9523 } }) } },
  installing: { fixture: { run: sampleRun({ kind: 'install', items: packages, current: 1 }) } },
  installQuiet: { fixture: { run: sampleRun({ kind: 'install', items: packages, current: 1, guide: { ...steam, vendor: 'Notes', button: null, quiet: true } }) } },
  updated: {
    fixture: { run: sampleRun({ kind: 'update', phase: 'done', current: null, items: [packages[0]!, runItem('Notes', { state: 'restart' }), ...packageNotes.map((note, i) => runItem(`Part ${i}`, { state: 'failed', note }))] }) },
  },
  managers: { fixture: managed, go: (page) => toManagers(page) },
  managersMissing: { fixture: managed, go: (page) => toManagers(page, 'pnpm') },
  managersFolder: { fixture: managed, go: (page) => toManagers(page, 'scoop') },
  managersAsk: {
    fixture: managed,
    go: async (page) => {
      await toManagers(page);
      await page.getByRole('switch', { name: 'Chocolatey' }).click();
    },
  },
  managersThere: { fixture: managed, go: (page) => toManagers(page, 'npm') },
  managersOff: { fixture: managed, go: (page) => toManagers(page, 'dotnet') },
  managersLinux: { fixture: managed, go: (page) => toManagers(page, 'brew') },
  managersLinker: { fixture: managed, go: (page) => toManagers(page, 'cargo') },
  managersSilent: { fixture: { ...managed, silent: { pip: 'slow' } }, go: (page) => toManagers(page, 'pip') },
  managersFailed: { fixture: { fail: { managers: 'broken' } }, go: (page) => page.locator('#sections .pages button').nth(2).click() },
  packages: { fixture: managed, go: (page) => toPackages(page) },
  packagesPicked: { fixture: managed, go: (page) => toPackages(page, 'npm:cowsay', 'pip:requests') },
  uninstalling: { fixture: { run: sampleRun({ kind: 'uninstall', items: [runItem('cowsay', { id: 'npm:cowsay', state: 'done' }), runItem('eslint', { id: 'npm:eslint', state: 'running' })], current: 1 }) } },
  uninstalled: {
    fixture: { run: sampleRun({ kind: 'uninstall', phase: 'done', current: null, items: [runItem('cowsay', { id: 'npm:cowsay', state: 'done' }), runItem('eslint', { id: 'npm:eslint', state: 'failed', note: 'said:npm error code EPERM' })] }) },
  },
  space: { fixture: { junk }, go: toSpace },
  spaceEmpty: { fixture: { junk: [] }, go: (page) => section(page, SPACE).click() },
  spaceFailed: { fixture: { fail: { junk: 'folders' } }, go: toSpace },
  spaceConfirm: { fixture: { junk }, go: clean },
  spaceCleaning: { fixture: { junk, stuck: ['clean'] }, go: cleanNow },
  spaceDone: {
    fixture: { junk, cleaned: { kb: 3300 * kb, files: 900, kept: 12 } },
    go: async (page) => {
      await cleanNow(page);
      await page.locator('#right .back').waitFor();
    },
  },
  devices: { fixture: { devices }, go: toDevices },
  devicesChecking: { fixture: { devices, stuck: ['checkDevices'] }, go: toDevices },
  devicesFailed: { fixture: { fail: { devices: 'broken' } }, go: toDevices },
  devicesNotOpened: {
    fixture: { devices, fail: { checkDevices: 'broken', openDevice: 'missing' } },
    go: async (page) => {
      await toDevices(page);
      await page.locator(MAIN).click();
      await page.getByRole('alert').nth(1).waitFor();
    },
  },
  report: { fixture: { history: past }, go: toReport },
  reportWritten: { go: written },
  reportNotOpened: {
    fixture: { fail: { openReport: 'start:31' } },
    go: async (page) => {
      await written(page);
      await page.locator(MAIN).click();
      await page.locator('#right [role="alert"]').waitFor();
    },
  },
  reportAim: {
    go: async (page) => {
      await written(page);
      await page.locator('.report .buttons .button').first().click();
      await section(page, HISTORY).click();
    },
  },
  reportCrop: { go: photographed },
  reportPicture: { go: cropped },
  reportSend: { fixture: { reportInfo: { sends: true } }, go: written },
  reportSending: {
    fixture: { reportInfo: { sends: true }, stuck: ['sendReport'] },
    go: async (page) => {
      await cropped(page);
      await page.locator(MAIN).click();
    },
  },
  reportSent: {
    fixture: { reportInfo: { sends: true } },
    go: async (page) => {
      await written(page);
      await page.locator(MAIN).click();
      await page.waitForFunction(() => !document.querySelector<HTMLTextAreaElement>('.report textarea')!.value);
    },
  },
  reportNotSent: {
    fixture: { reportInfo: { sends: true }, fail: { sendReport: 'offline' } },
    go: async (page) => {
      await cropped(page);
      await page.locator(MAIN).click();
      await page.locator('#right [role="alert"]').waitFor();
    },
  },
  reportOpened: {
    go: async (page) => {
      await cropped(page);
      await page.locator(MAIN).click();
      await page.locator('#right .other').nth(1).waitFor();
    },
  },
  crashed: { fixture: { crashed: true }, go: (page) => page.locator('#right .notes .link').waitFor() },
  leftovers: { fixture: { run: gone, leftovers }, go: (page) => page.locator('.find-row').first().waitFor() },
  leftoversMore: { fixture: { run: goneMore, leftovers }, go: (page) => page.locator('.left summary').click() },
  leftoversExplained: {
    fixture: { run: gone, leftovers: { finds: finds.slice(5) }, settings: { ai: { service: 'claude', model: null } }, explained: { [finds[5]!.mark]: 'In diesem Ordner legt der Hersteller die Lizenzen aller seiner Programme ab. Ohne ihn fragt ein anderes Programm von ihm vielleicht neu nach dem Schlüssel.' } },
    go: async (page) => {
      await page.locator('.ask .link').click();
      await page.locator('.said').waitFor();
    },
  },
  leftoversTrouble: {
    fixture: { run: gone, leftovers: { finds: finds.slice(5) }, settings: { ai: { service: 'ollama', model: null } }, fail: { explain: 'notRunning' } },
    go: async (page) => {
      await page.locator('.ask .link').click();
      await page.locator('.ask .notice').waitFor();
    },
  },
  leftoversNone: { fixture: { run: gone }, go: (page) => page.locator('.left p').waitFor() },
  leftoversRestart: { fixture: { run: gone, leftovers: { restart: ['Sound Panel'] } }, go: (page) => page.locator('.left p').waitFor() },
  leftoversFailed: { fixture: { run: gone, fail: { leftovers: 'noBackup' } }, go: (page) => page.locator('.left .link').waitFor() },
  leftoversEvery: {
    fixture: { run: gone, leftovers: { finds: [...everyCode.map((why, i) => sampleFind(`C:\\Sample\\Why ${i}`, { why })), ...everyBut.map((but, i) => sampleFind(`C:\\Sample\\But ${i}`, { but, group: 'unclear', why: 'similar' }))] } },
    go: (page) => page.locator('.find-row').first().waitFor(),
  },
  leftoversAsks: {
    fixture: { run: gone, leftovers, stuck: ['clear'] },
    go: async (page) => {
      await page.locator(MAIN).click();
      await send(page, 'outside', { asks: { file: 'janitor-helper.exe' }, others: false });
      await page.locator('#right .helper').waitFor();
    },
  },
  leftoversCleared: {
    fixture: {
      run: gone,
      leftovers: { finds: [...finds, ...everyStay.map((_, i) => sampleFind(`C:\\Sample\\Part ${i}`))] },
      stayed: everyStay.map((note, i) => ({ path: `C:\\Sample\\Part ${i}`, note })),
    },
    go: async (page) => {
      await page.locator(MAIN).click();
      await page.locator('.left ul').first().waitFor();
    },
  },
  leftoversRefused: {
    fixture: { run: gone, leftovers, fail: { clear: 'busy' } },
    go: async (page) => {
      await page.locator(MAIN).click();
      await page.locator('#right [role="alert"]').waitFor();
    },
  },
  history: { fixture: historyFixture, go: toHistory },
  historyLeft: {
    fixture: { ...historyFixture, leftovers },
    go: async (page) => {
      await toHistory(page);
      await page.locator('#right .do .button').first().click();
      await page.locator('.find-row').first().waitFor();
    },
  },
  historyUpdate: {
    fixture: historyFixture,
    go: async (page) => {
      await toHistory(page);
      await page.locator('.entry').nth(1).click();
    },
  },
  historyDelete: {
    fixture: historyFixture,
    go: async (page) => {
      await toHistory(page);
      await page.locator('#right .do .button').last().click();
      await page.locator('#right .do [role="group"]').waitFor();
    },
  },
  historyRefused: {
    fixture: { ...historyFixture, fail: { restore: 'the settings of before are in C:\\Users\\Sample\\AppData' } },
    go: async (page) => {
      await toHistory(page);
      await page.locator('#right .run .link').first().click();
      await page.getByRole('alert').waitFor();
    },
  },
  historyNone: { go: (page) => section(page, HISTORY).click() },
  historyFailed: { fixture: { fail: { history: 'broken' } }, go: toHistory },
  intro: { fixture: { settings: { introSeen: false } }, go: (page) => introStop(page, 0) },
  introList: { fixture: { settings: { introSeen: false } }, go: (page) => introStop(page, 1) },
  introRight: { fixture: { settings: { introSeen: false } }, go: (page) => introStop(page, 2) },
  introUpdates: { fixture: { updates, settings: { introSeen: false } }, go: (page) => introStop(page, 3) },
  introSpace: { fixture: { settings: { introSeen: false } }, go: (page) => introStop(page, 5) },
  settings: { go: (page) => page.locator('#sections .last button').last().click() },
  settingsInRun: { fixture: { run: sampleRun() }, go: (page) => page.locator('#sections .last button').last().click() },
  aiModels: { fixture: { models: MODELS, settings: { ai: { service: 'ollama', model: 'small:4b' } } }, go: toSettings },
  aiModel: { fixture: { models: ['small:4b'], settings: { ai: { service: 'ollama', model: 'small:4b' } } }, go: toSettings },
  aiLooking: { fixture: { stuck: ['aiModels'], settings: { ai: { service: 'ollama', model: null } } }, go: toSettings },
  aiNotRunning: { fixture: { fail: { aiModels: 'notRunning' }, settings: { ai: { service: 'ollama', model: null } } }, go: toSettings },
  aiNoKey: { fixture: { settings: { ai: { service: 'claude', model: null } } }, go: toSettings },
  aiBadKey: {
    fixture: { fail: { aiSaveKey: 'key' }, settings: { ai: { service: 'chatGpt', model: null } } },
    go: async (page) => {
      await toSettings(page);
      await page.locator('.ai input').fill('half a page');
      await page.keyboard.press('Enter');
      await page.getByRole('alert').waitFor();
    },
  },
  aiKey: { fixture: { keys: ['chatGpt'], settings: { ai: { service: 'chatGpt', model: null } } }, go: toSettings },
  aiKeyAsk: {
    fixture: { keys: ['claude'], settings: { ai: { service: 'claude', model: null } } },
    go: async (page) => {
      await toSettings(page);
      await page.locator('.ai .buttons .button').click();
      await page.locator('.ai .button.main').waitFor();
    },
  },
};
