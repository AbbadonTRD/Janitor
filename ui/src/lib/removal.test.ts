import { expect, test } from 'vitest';
import { runItem, sampleRun } from '../../tests/samples.ts';
import type { Guide, PreviewItem, RemovePreview } from '../bridge/types.ts';
import { again, isOver, itemState, note, progress, screen, steps } from './removal.ts';

const item = (id: string, more: Partial<PreviewItem> = {}): PreviewItem => ({ id, removal: 'silent', settingsKb: null, running: [], asksAgain: false, games: [], blocked: null, ...more });
const preview = (items: PreviewItem[], more: Partial<RemovePreview> = {}): RemovePreview => ({ items, windows: 0, neededKb: 0, freeKb: 1, asksWindows: false, restorePoint: false, ...more });
const join = (names: string[]) => names.join('+');
const all = (p: RemovePreview) => steps(p, (id) => id.toUpperCase(), join, 'Yes', (kb) => `${kb} KB`);
/** The first step without settings is always the same. */
const plan = (p: RemovePreview) => all(p).map(({ title }) => title).filter(([key]) => key !== 'stepNoSave');
const look = (more: Parameters<typeof sampleRun>[0]) => screen(sampleRun(more), join, 'Yes');
const answers = (more: Parameters<typeof sampleRun>[0]) => look(more).actions.map((a) => a.answer);
const guide = (more: Partial<Guide> = {}): Guide => ({ vendor: 'Steam', button: null, quiet: false, window: true, covers: [], ...more });

test('steps come in the order they happen', () => {
  const items = [item('s'), item('e', { removal: 'entryOnly' }), item('g', { removal: 'steam' }), item('w', { removal: 'ownWindow' })];
  expect(plan(preview(items, { windows: 2, asksWindows: true }))).toEqual([['stepAsk', { b: 'Yes' }], ['stepWindow', { x: 'W' }], ['stepSteam', { n: 1 }], ['stepSilent', { n: 2 }]]);
});

test('three windows are one step, a shared window counts once', () => {
  const own = ['a', 'b', 'c'].map((id) => item(id, { removal: 'ownWindow' }));
  expect(plan(preview(own, { windows: 3 }))).toEqual([['stepWindows', { n: 3 }]]);
  expect(all(preview(own, { windows: 1 })).at(-1)).toMatchObject({ title: ['stepWindows', { n: 1 }], text: ['stepShared', { L: 'A+B+C' }], yours: true });
});

test('the backup is a step and says what it found', () => {
  expect(all(preview([item('a', { settingsKb: 3 }), item('b', { settingsKb: 4 })]))[0]).toEqual({ glyph: 'backup', title: ['stepSave'], text: ['stepSaveText', { g: '7 KB' }] });
  expect(all(preview([item('a', { settingsKb: 3 }), item('b')]))[0]!.text).toEqual(['stepSaveSome', { g: '3 KB', L: 'B' }]);
  expect(all(preview([item('a')]))[0]!.title).toEqual(['stepNoSave']);
});

test('all questions of Windows are one step, where the first of them comes', () => {
  const items = [item('a', { asksAgain: true }), item('b', { asksAgain: true })];
  expect(all(preview(items)).map((s) => s.glyph)).toEqual(['backup', 'ask', 'remove']);
  expect(all(preview(items))[1]!.text).toEqual(['stepAskText', { n: 2 }]);
  expect(all(preview(items, { asksWindows: true }))[0]!.text).toEqual(['stepAskText', { n: 3 }]);
});

test('a single program needs no number', () => {
  expect(plan(preview([item('a')]))).toEqual([['stepSilentIt']]);
});

test('what is blocked is no step', () => {
  expect(plan(preview([item('a', { blocked: 'needsSetup' }), item('b')]))).toEqual([['stepSilent', { n: 1 }]]);
  expect(plan(preview([item('a', { blocked: 'needsSetup' })], { asksWindows: true }))).toEqual([]);
  // Windows makes its point after the backup and before the first program.
  expect(plan(preview([item('b')], { asksWindows: true, restorePoint: true })).map(([key]) => key)).toEqual(['stepAsk', 'stepPoint', 'stepSilentIt']);
});

test('every code of the plan has a sentence, others show themselves', () => {
  for (const code of ['running:Notes', 'exit:1603', 'hash', 'busy', 'space', 'noEffect', 'reinstall', 'stopped', 'locked', 'locked:a.dll', 'interrupted', 'installerBusy', 'alreadyGone', 'entry', 'unreadable', 'changed', 'driveMissing', 'noCommand', 'itself', 'needsSetup', 'denied', 'ended', 'start:80070005'])
    expect(note(code)[0], code).not.toBe('noteUnknown');
  expect(note('running:Notes: 2')).toEqual(['noteRunning', { x: 'Notes: 2' }]);
  expect(note('locked')).not.toEqual(note('locked:a.dll'));
  for (const code of ['moon:7', 'exit', 'toString']) expect(note(code)).toEqual(['noteUnknown', { x: code }]);
});

test('the title of a guide is the next click', () => {
  expect(look({ guide: guide({ button: 'Uninstall' }) }).title).toEqual(['guideButton', { x: 'Steam', b: 'Uninstall' }]);
  expect(look({ guide: guide() }).title).toEqual(['guideFollow', { x: 'Steam' }]);
  expect(answers({ guide: guide() })).toEqual(['showWindow', 'pause', 'cancel']);
  expect(look({ guide: guide({ covers: ['A', 'B'] }) }).texts).toEqual([['guideCovers', { L: 'A+B' }]]);
});

test('a quiet window offers three ways out, and no button for a window that is not there', () => {
  expect(answers({ guide: guide({ quiet: true, window: false }) })).toEqual(['wait', 'endAndGoOn']);
  expect(answers({ guide: guide({ quiet: true }) })).toEqual(['showWindow', 'wait', 'endAndGoOn']);
});

test('still there wins over the guide', () => {
  const items = [runItem('Alpha', { state: 'stillThere', note: 'exit:5' })];
  expect(look({ items, guide: guide({ quiet: true }) })).toMatchObject({ title: ['stillThere', { x: 'Alpha' }], texts: [['stillThereText'], ['noteExit', { x: '5' }]] });
  expect(answers({ items })).toEqual(['again', 'skip', 'stopAll']);
});

test('cancelling is always possible, stopping after this one only while more are waiting', () => {
  expect(answers({})).toEqual(['pause', 'cancel']);
  expect(answers({ pausing: true })).toEqual(['cancel']);
  // It is about to begin, there is no "this one" yet.
  expect(answers({ kind: 'update', current: null, items: [runItem('Alpha')] })).toEqual(['cancel']);
  expect(answers({ items: [runItem('Alpha', { state: 'running' })] })).toEqual(['cancel']);
});

test('cancelling asks again only when something is being changed already', () => {
  const sure = (more: Parameters<typeof sampleRun>[0]) => look(more).actions.find((a) => a.answer === 'cancel')!.sure ?? false;
  const live = (step: 'preparing' | 'downloading' | 'installing') => ({ kind: 'update' as const, live: { step, doneKb: 0, totalKb: 0 } });
  expect([sure({ kind: 'update' }), sure(live('preparing')), sure(live('downloading')), sure(live('installing')), sure({})]).toEqual([false, false, false, true, true]);
});

const waits = { asks: { file: 'tool-setup.exe' }, others: false };
test('the question of Windows comes before everything else', () => {
  const run = sampleRun({ kind: 'update', guide: guide({ quiet: true }) });
  const now = screen(run, join, 'Yes', waits);
  expect(now).toMatchObject({ title: ['consent', { b: 'Yes' }], yours: true });
  expect(now.texts).toEqual([['asksFile', { x: 'tool-setup.exe' }]]);
  expect(now.actions.map((a) => a.answer)).toEqual(['showQuestion', 'cancel']);
  // Also while Windows asks for the helper, before anything began.
  expect(screen({ ...run, phase: 'consent' }, join, 'Yes', waits).actions.map((a) => a.answer)).toEqual(['showQuestion']);
  expect(progress(run, String, waits).says).toEqual(['liveAsks']);
  // Windows does not always name the file, then the program that has its turn says enough.
  const unnamed = { asks: { file: null }, others: false };
  const alpha = sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running' })] });
  expect(screen(alpha, join, 'Yes', unnamed).texts).toEqual([['asksFile', { x: 'Alpha' }]]);
  expect(screen({ ...alpha, current: null }, join, 'Yes', unnamed).texts).toEqual([['asksNoFile']]);
  // The helper is introduced with its key, no other program is.
  const helper = { asks: { file: 'Janitor-Helper.exe' }, others: false };
  expect(screen(run, join, 'Yes', helper)).toMatchObject({ helper: true, texts: [['asksHelper']] });
  expect(screen({ ...run, phase: 'consent' }, join, 'Yes')).toMatchObject({ helper: true, texts: [['asksHelper']] });
  expect(now.helper).toBeUndefined();
  // The run is over, whatever Windows still shows.
  expect(screen(sampleRun({ phase: 'done', current: null }), join, 'Yes', waits).yours).toBe(false);
});

test('it says when another installation is in the way, but only while nothing else happens', () => {
  const others = { asks: null, others: true };
  const run = (step?: 'downloading') => sampleRun({ kind: 'update', live: step ? { step, doneKb: 1, totalKb: 2 } : null });
  expect(progress(run(), String, others).says).toEqual(['liveOthers']);
  expect(screen(run(), join, 'Yes', others).texts).toContainEqual(['othersText']);
  expect(progress(run('downloading'), String, others)).toEqual({ says: ['liveDownloading'], amount: ['liveSize', { x: '1', y: '2' }] });
  // The helper sees what arrives, but not how much there will be.
  expect(progress(sampleRun({ kind: 'update', live: { step: 'downloading', doneKb: 7, totalKb: 0 } }), String).amount).toEqual(['liveLoaded', { x: '7' }]);
  const busy = sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running', note: 'busy' })] });
  expect(progress(busy, String).says).toEqual(['liveOthers']);
});

test('only what did not work is tried again', () => {
  const items = [runItem('A', { state: 'done' }), runItem('B', { state: 'failed', note: 'needsOther' }), runItem('C', { state: 'skipped', note: 'cancelled' }), runItem('D', { state: 'skipped', note: 'goesOn' })];
  expect(again(sampleRun({ kind: 'update', phase: 'done', items }))).toEqual(['hkcu:b', 'hkcu:c']);
  expect(again(sampleRun({ kind: 'remove', phase: 'done', items }))).toEqual([]);
  expect(again(sampleRun({ kind: 'update', items }))).toEqual([]);
  // After a no to Windows nothing has begun, so all of it can.
  const none = [runItem('d', { state: 'waiting' }), runItem('e', { state: 'waiting' })];
  expect(again(sampleRun({ kind: 'update', phase: 'denied', items: none }))).toEqual(['hkcu:d', 'hkcu:e']);
});

test('the result says what is gone and what stayed', () => {
  const items = [runItem('Alpha', { state: 'done' }), runItem('Beta', { state: 'restart' }), runItem('Gamma', { state: 'failed' })];
  expect(look({ phase: 'done', items, alsoGone: ['Delta'] })).toMatchObject({ title: ['gone', { n: 2 }], texts: [['stayed', { n: 1 }], ['alsoGone', { L: 'Delta' }], ['restartNeeded']] });
  // A failed uninstaller may have changed something, so nobody claims the opposite.
  expect(look({ phase: 'done', items: [items[2]!] })).toMatchObject({ title: ['denied'], texts: [] });
  expect(look({ phase: 'done', items: [runItem('Alpha', { state: 'notSaved' })] }).texts).toEqual([['nothingChanged']]);
});

test('a result has no button, only a way back', () => {
  for (const phase of ['done', 'denied', 'nothingSaved'] as const) expect([answers({ phase }), isOver(sampleRun({ phase }))]).toEqual([[], true]);
  expect(isOver(sampleRun())).toBe(false);
});

test('what never had its turn is not waiting any more at the end', () => {
  expect(itemState(runItem('Alpha'), sampleRun())).toBe('itemWaiting');
  expect(itemState(runItem('Alpha'), sampleRun({ phase: 'done' }))).toBe('itemNotStarted');
});

test('updates and installs have words of their own', () => {
  const join = (names: string[]) => names.join();
  const items = [runItem('Alpha', { state: 'done' }), runItem('Beta', { state: 'failed', note: 'noEffect' })];
  expect(screen(sampleRun({ kind: 'update' }), join, 'Ja').title).toEqual(['updatingIt', { x: 'Alpha' }]);
  expect(screen(sampleRun({ kind: 'install' }), join, 'Ja').texts).toContainEqual(['nothingToDo']);
  const done = screen(sampleRun({ kind: 'install', phase: 'done', current: null, items }), join, 'Ja');
  expect([done.title, done.texts]).toEqual([['installedCount', { n: 1 }], [['notDone', { n: 1 }]]]);
  expect(itemState(items[0]!, sampleRun({ kind: 'update' }))).toBe('itemUpdated');
  expect(note('noEffect', 'update')).toEqual(['noteStillOld']);
  for (const code of ['inUse', 'installerBusy', 'space', 'reinstall', 'denied', 'refusesAdministrator', 'hash', 'cancelled', 'offline', 'restartFirst', 'notChecked', 'ended', 'stopped', 'busy', 'winget:8a150011', 'start:2', 'needsOther', 'installer', 'memory', 'forbidden', 'notForThisPc', 'goesOn', 'helperLost'])
    expect(note(code, 'update')[0], code).not.toBe('noteUnknown');
  expect(note('inUse:Riot Client, ollama', 'update')).toEqual(['noteHeldBy', { x: 'Riot Client, ollama' }]);
  // That somebody has its files open is likely the reason, but the installer did not say so.
  expect(note('installer:Riot Client', 'update')).toEqual(['noteInstallerHeld', { x: 'Riot Client' }]);
  // Written down by an older version, which did not know this one yet.
  expect(note('winget:8A150104', 'update')).toEqual(['noteNeedsOther', { x: '' }]);
});
