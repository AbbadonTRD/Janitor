import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, send } from './helpers';
import { runItem, sampleBackup, sampleFind, sampleRun, savedProgram } from './samples';

const right = (page: Page) => page.getByRole('complementary');
const button = (page: Page, name: RegExp | string) => right(page).getByRole('button', { name });
const box = (page: Page, name: RegExp) => right(page).getByRole('checkbox', { name });
const over = sampleRun({ phase: 'done', current: null, items: [runItem('Alpha', { state: 'done' })], backup: 5 });
const finds = [
  sampleFind('C:\\Program Files\\Alpha', { machine: true }),
  sampleFind('C:\\Users\\Sample\\Start\\Alpha.lnk', { kind: 'shortcut', kb: 1, why: 'starts:alpha.exe' }),
  sampleFind('C:\\Users\\Sample\\AppData\\Roaming\\Alpha', { group: 'settings', why: 'name', kb: 90 }),
  sampleFind('C:\\Users\\Sample\\AppData\\Local\\Alpha Tools', { group: 'unclear', why: 'similar', but: 'other:notes.txt' }),
  sampleFind('D:\\Pictures\\Alpha', { group: 'untouched', why: 'home', but: 'personal:cat.jpg' }),
];
const leftovers = { finds, asksWindows: true };

test('only what surely belongs to the program is chosen from the start', async ({ page }) => {
  await open(page, { run: over, leftovers });
  await expect(right(page).getByRole('heading')).toHaveText(['Alpha ist weg', 'Das ist noch da']);
  expect(await given(page, 'leftovers')).toEqual([5]);
  await expect(right(page).getByRole('checkbox')).toHaveCount(4);
  await expect(right(page).getByRole('checkbox', { checked: true })).toHaveCount(2);
  await expect(right(page)).toContainText('Es startet alpha.exe, und das gibt es nicht mehr.');
  await expect(right(page)).toContainText('Enthält auch andere Dateien, zum Beispiel notes.txt.');
  // Out of reach: said why, and nobody can tick it.
  await right(page).getByText('1 Fund bleibt unangetastet').click();
  await expect(right(page)).toContainText('Enthält vielleicht eigene Dateien, zum Beispiel cat.jpg.');
  await box(page, /Roaming/).check();
  await expect(button(page, '3 Reste wegräumen')).toBeVisible();
});

test('clears exactly what is ticked and says what stayed', async ({ page }) => {
  await open(page, { run: over, leftovers });
  await expect(right(page)).toContainText('Windows fragt vorher einmal.');
  await box(page, /Program Files/).uncheck();
  await expect(right(page)).not.toContainText('Windows fragt vorher einmal.');
  await box(page, /Alpha Tools/).check();
  await answerWith(page, { leftovers: { finds: finds.slice(2) }, stayed: [{ path: finds[3]!.path, note: 'locked:tool.exe' }] });
  await button(page, '2 Reste wegräumen').click();
  expect(await given(page, 'clear')).toEqual([[5, [finds[1]!.mark, finds[3]!.mark]]]);
  await expect(right(page)).toContainText('1 Rest ist weggeräumt');
  await expect(right(page)).toContainText('Ein anderes Programm sperrt tool.exe.');
  // The rest is still there, and nothing of it is chosen by itself.
  await expect(right(page).getByRole('checkbox', { checked: true })).toHaveCount(0);
  await expect(button(page, /wegräumen/)).toHaveCount(0);
});

test('while it works Windows may ask, and the page shows where', async ({ page }) => {
  await open(page, { run: over, leftovers, stuck: ['clear'] });
  await button(page, /wegräumen/).click();
  await expect(right(page)).toContainText('Janitor räumt weg.');
  await expect(button(page, 'Zurück')).toHaveCount(0);
  await box(page, /Roaming/).click({ force: true });
  await expect(box(page, /Roaming/)).not.toBeChecked();
  await send(page, 'outside', { asks: { file: 'janitor-helper.exe' }, others: false });
  await expect(right(page)).toContainText('Klick im Fenster von Windows auf «Ja»');
  await button(page, 'Frage zeigen').click();
  expect(await given(page, 'answer')).toEqual(['showQuestion']);
  // Another page does not take the result away.
  await page.getByRole('navigation').getByRole('button', { name: 'Updates' }).click();
  expect(await given(page, 'answer')).toEqual(['showQuestion']);
});

test('nothing left, not readable, or first a restart', async ({ page }) => {
  await open(page, { run: over });
  await expect(right(page)).toContainText('Janitor hat nichts gefunden, was übrig blieb.');
  await open(page, { run: over, leftovers: { restart: ['Alpha'] } });
  await expect(right(page)).toContainText('Starte zuerst Windows neu. Danach suchst du im Verlauf nach Resten von Alpha.');
  await expect(right(page)).not.toContainText('nichts gefunden');
  await open(page, { run: over, fail: { leftovers: 'noBackup' } });
  await expect(right(page)).toContainText('Janitor konnte nicht nachsehen');
  await answerWith(page, { fail: {}, leftovers });
  await button(page, 'Nochmals versuchen').click();
  await expect(right(page).getByRole('checkbox')).toHaveCount(4);
});

test('nobody looks after an update, or when everything stayed', async ({ page }) => {
  await open(page, { run: { ...over, kind: 'update', backup: null }, leftovers });
  await expect(right(page).getByRole('heading')).toHaveCount(1);
  await open(page, { run: { ...over, items: [runItem('Alpha', { state: 'failed', note: 'exit:2' })] }, leftovers });
  await expect(right(page).getByRole('heading')).toHaveCount(1);
  expect(await given(page, 'leftovers')).toEqual([]);
});

test('the history finds leftovers later and brings back what was cleared', async ({ page }) => {
  const cleared = [
    { program: 'hkcu:alpha', kind: 'folder' as const, path: 'C:\\Old\\Alpha', kb: 1024 },
    { program: 'hkcu:alpha', kind: 'key' as const, path: 'HKCU\\Software\\Alpha', kb: 1024 },
  ];
  const backups = [sampleBackup({ id: 5, programs: [savedProgram('Alpha', { hasSettings: false, installed: false })], cleared })];
  await open(page, { history: [{ ...over, restorePoint: 'made' }], backups, leftovers });
  await page.getByRole('navigation').getByRole('button', { name: 'Verlauf' }).click();
  await expect(right(page)).toContainText('2 Reste weggeräumt, 2 MB.');
  await expect(right(page).getByRole('checkbox')).toHaveCount(0);
  await button(page, 'Nach Resten suchen').click();
  await expect(right(page).getByRole('checkbox')).toHaveCount(4);
  await button(page, 'Zurück').click();

  await answerWith(page, { stayed: [{ path: 'C:\\Old\\Alpha', note: 'taken' }], backups: [{ ...backups[0]!, cleared: cleared.slice(0, 1) }] });
  await button(page, 'Reste von Alpha zurückholen').click();
  expect(await given(page, 'bringBack')).toEqual([[5, 'hkcu:alpha']]);
  await expect(right(page).getByRole('alert')).toContainText('Alpha: Dort liegt inzwischen etwas anderes.');
  await expect(right(page)).toContainText('1 Rest weggeräumt, 1 MB.');

  await button(page, 'Systemwiederherstellung öffnen').click();
  expect(await given(page, 'openRestore')).toHaveLength(1);
});

test('an entry alone takes no room, so no size is made up', async ({ page }) => {
  const cleared = [{ program: 'hkcu:alpha', kind: 'key' as const, path: 'HKCU\\Software\\Alpha', kb: 0 }];
  const backups = [sampleBackup({ id: 5, programs: [savedProgram('Alpha', { hasSettings: false, installed: false })], cleared })];
  await open(page, { history: [over], backups, leftovers });
  await page.getByRole('navigation').getByRole('button', { name: 'Verlauf' }).click();
  await expect(right(page)).toContainText('1 Rest weggeräumt.');
});

test('the preview names the restore point', async ({ page }) => {
  await open(page, { run: sampleRun({ phase: 'backup', current: null, live: { step: 'point', doneKb: 0, totalKb: 0 } }) });
  await expect(right(page)).toContainText('Windows legt einen Wiederherstellungspunkt an');
});

test('the own AI explains what is unclear and chooses nothing', async ({ page }) => {
  const unclear = finds[3]!;
  await open(page, { run: over, leftovers, settings: { ai: { service: 'claude', model: null } }, explained: { [unclear.mark]: 'Tick me <b>now</b>.' } });
  expect(await given(page, 'explain')).toEqual([]);
  await button(page, 'Claude fragen, was das ist').click();
  // Nothing but the unclear ones, and what comes back is only text.
  expect(await given(page, 'explain')).toEqual([[5, [unclear.mark]]]);
  await expect(right(page)).toContainText('Claude: Tick me <b>now</b>.');
  await expect(box(page, /Alpha Tools/)).not.toBeChecked();
  await expect(right(page)).toContainText('Eine KI kann sich irren.');
  await expect(button(page, /fragen, was das ist/)).toHaveCount(0);
});

test('an AI that does not answer says why, and asking again is possible', async ({ page }) => {
  await open(page, { run: over, leftovers, settings: { ai: { service: 'ollama', model: null } }, fail: { explain: 'notRunning' } });
  await button(page, 'Ollama fragen, was das ist').click();
  await expect(right(page)).toContainText('Ollama läuft auf diesem PC nicht.');
  await answerWith(page, { fail: {}, explained: { [finds[3]!.mark]: 'A folder.' } });
  await button(page, 'Ollama fragen, was das ist').click();
  await expect(right(page)).toContainText('Ollama: A folder.');
  await expect(right(page)).not.toContainText('läuft auf diesem PC nicht');
});

test('while a model on this PC thinks, the page says that it can take long', async ({ page }) => {
  const slow = 'Ohne starke Grafikkarte kann das ein paar Minuten dauern.';
  for (const service of ['ollama', 'claude'] as const) {
    await open(page, { run: over, leftovers, settings: { ai: { service, model: null } }, stuck: ['explain'] });
    await button(page, /fragen, was das ist/).click();
    await expect(right(page)).toContainText('Janitor wartet auf');
    await expect(right(page).getByText(slow)).toHaveCount(service === 'ollama' ? 1 : 0);
  }
});

test('without an AI nothing is asked, and the way to the settings is there', async ({ page }) => {
  await open(page, { run: over, leftovers });
  await expect(right(page)).toContainText('Eine eigene KI kann dir erklären, was das ist.');
  await button(page, 'KI auswählen').click();
  await expect(page.getByRole('radiogroup', { name: 'Eigene KI' })).toBeVisible();
  expect(await given(page, 'explain')).toEqual([]);
});
