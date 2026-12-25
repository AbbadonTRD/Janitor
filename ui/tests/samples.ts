import type { Backup, BackupProgram, Device, Leftover, Program, Junk, Run, RunItem, Update } from '../src/bridge/types.ts';

/** An invented program for the tests. */
export const sample = (id: string, more: Partial<Program> = {}): Program => ({
  id,
  name: id.split(':')[1] ?? id,
  version: '1.0',
  publisher: null,
  sizeKb: 1024,
  sizeMeasured: false,
  installed: '2026-08-13',
  location: null,
  command: 'uninstall.exe',
  quietCommand: null,
  iconSource: null,
  kind: 'other',
  group: 'apps',
  removal: 'ownWindow',
  ...more,
});

/** One program in a run. The name comes from the id. */
export const runItem = (name: string, more: Partial<RunItem> = {}): RunItem => ({
  id: `hkcu:${name.toLowerCase()}`,
  name,
  removal: 'ownWindow',
  state: 'waiting',
  from: null,
  to: null,
  note: null,
  ...more,
});

/** An invented run that removes programs. */
export const sampleRun = (more: Partial<Run> = {}): Run => ({
  id: 1,
  kind: 'remove',
  at: '2026-12-23T10:00:00',
  phase: 'working',
  items: [runItem('Alpha', { state: 'running' }), runItem('Beta')],
  current: 0,
  guide: null,
  live: null,
  pausing: false,
  restorePoint: null,
  backup: 1,
  alsoGone: [],
  ...more,
});

/** An invented update. */
export const sampleUpdate = (name: string, more: Partial<Update> = {}): Update => ({
  id: `Sample.${name}`,
  source: 'winget',
  name,
  from: '5.1',
  to: '5.2',
  scope: 'user',
  unknownVersion: false,
  asksOnce: false,
  running: [],
  program: null,
  ...more,
});

/** Files nobody misses. */
export const sampleJunk = (id: Junk['id'], more: Partial<Junk> = {}): Junk => ({ id, kb: 512 * 1024, files: 40, usual: id !== 'shaders' && id !== 'bin', open: [], ...more });

export const savedProgram = (name: string, more: Partial<BackupProgram> = {}): BackupProgram => ({ id: `hkcu:${name.toLowerCase()}`, name, version: '1.0', hasSettings: true, restored: false, installed: true, ...more });
export const sampleBackup = (more: Partial<Backup> = {}): Backup => ({ id: 1, at: '2026-12-23T10:00:00', sizeKb: 40 * 1024, programs: [savedProgram('Alpha'), savedProgram('Beta', { installed: false })], cleared: [], ...more });

/** Something a removed program left behind. */
export const sampleFind = (path: string, more: Partial<Leftover> = {}): Leftover => ({ mark: path.toLowerCase(), program: 'Alpha', kind: 'folder', path, kb: 2048, group: 'sure', why: 'home', but: null, machine: false, ...more });

export const sampleDevice = (name: string, more: Partial<Device> = {}): Device => ({ id: name, kind: 'graphics', name, vendor: 'Sample', version: '25.9.1', date: '2026-09-02', state: 'current', latest: null, checked: '2026-12-24T09:10:00', opens: 'adrenalin', ...more });
