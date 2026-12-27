import { expect, test, type Page } from '@playwright/test';
import type { Fixture } from '../src/bridge/fixture.ts';
import { answerWith, given, open, send } from './helpers';
import { runItem, sampleRun } from './samples';
import { pick, programs } from './states';

const right = (page: Page) => page.getByRole('complementary');
const button = (page: Page, name: string | RegExp) => right(page).getByRole('button', { name, exact: true });
const start = async (page: Page, fixture: Fixture, ...names: string[]) => {
  await open(page, { programs, ...fixture });
  await pick(page, ...names);
};

test('the preview says what will happen, in order', async ({ page }) => {
  await start(page, { preview: { items: { 'hkcu:notes': { settingsKb: 33 * 1024 }, 'hkcu:runtime': { settingsKb: null, asksAgain: true } } } }, 'Alpha', 'Notes', 'Runtime', 'Space Farm');
  await expect(right(page).locator('.steps b')).toHaveText(['Klick auf «Ja»', 'Einstellungen sichern', 'Alpha öffnet ein Fenster', 'Steam öffnet 1 Fenster', 'Janitor entfernt 2 Programme']);
  await expect(right(page)).toContainText('37 MB. Keine gefunden bei Runtime.');
  await button(page, '4 Programme entfernen').click();
  expect(await given(page, 'startRemove')).toEqual([['hkcu:alpha', 'hkcu:notes', 'hkcu:runtime', 'hkcu:game']]);
});

test('no settings at all is said plainly', async ({ page }) => {
  await start(page, { preview: { items: { 'hkcu:alpha': { settingsKb: null } } } }, 'Alpha');
  await expect(right(page)).toContainText('Keine Einstellungen gefunden.');
});

test('several clicks ask once, the button waits', async ({ page }) => {
  // A clock of its own, so it does not matter how fast the PC is.
  await page.clock.install();
  await open(page, { programs, hold: true });
  await page.clock.pauseAt(Date.now() + 3_600_000);
  for (const name of ['Alpha', 'Notes', 'Runtime']) {
    await pick(page, name);
    await page.clock.runFor(100);
  }
  await expect(button(page, '3 Programme entfernen')).toBeDisabled();
  expect(await given(page, 'previewRemove')).toEqual([]);
  await page.clock.resume();
  await expect.poll(() => given(page, 'previewRemove')).toEqual([['hkcu:alpha', 'hkcu:notes', 'hkcu:runtime']]);
  await button(page, '3 Programme entfernen').click({ force: true });
  expect(await given(page, 'startRemove')).toEqual([]);
  await page.evaluate(() => window.__ANSWER__(0));
  await expect(button(page, '3 Programme entfernen')).toBeEnabled();
});

test('an answer for an older selection is ignored', async ({ page }) => {
  await start(page, { hold: true }, 'Alpha');
  await expect.poll(async () => (await given(page, 'previewRemove')).length).toBe(1);
  await pick(page, 'Space Farm');
  await expect.poll(async () => (await given(page, 'previewRemove')).length).toBe(2);
  await page.evaluate(() => window.__ANSWER__(1));
  await expect(right(page).locator('.steps li')).toHaveCount(4);
  await page.evaluate(() => window.__ANSWER__(0));
  await page.waitForTimeout(50);
  await expect(right(page).locator('.steps li')).toHaveCount(4);
  await expect(button(page, '2 Programme entfernen')).toBeEnabled();
});

test('a failed preview can be tried again', async ({ page }) => {
  await start(page, { fail: { preview: 'broken' } }, 'Alpha');
  await expect(right(page).getByRole('alert')).toContainText('konnte nicht prüfen');
  await expect(button(page, '1 Programm entfernen')).toBeDisabled();
  await answerWith(page, { fail: {} });
  await button(page, 'Nochmals versuchen').click();
  await expect(button(page, '1 Programm entfernen')).toBeEnabled();
});

test('the questions of Windows are counted', async ({ page }) => {
  const items = { 'hkcu:alpha': { asksAgain: true }, 'hkcu:notes': { asksAgain: true } };
  await start(page, { preview: { asksWindows: false, items } }, 'Alpha', 'Notes');
  await expect(right(page)).toContainText('Windows fragt 2 Mal.');
  await expect(right(page).locator('.steps b').first()).toHaveText('Einstellungen sichern');
  // Windows asks later, so the app still asks before anything begins.
  await button(page, '2 Programme entfernen').click();
  await expect(right(page)).toContainText('2 Programme jetzt entfernen?');
  await answerWith(page, { preview: { items } });
  await pick(page, 'Runtime');
  await expect(right(page)).toContainText('Windows fragt 3 Mal.');
});

test('every reason to stay has its own sentence', async ({ page }) => {
  await start(page, { preview: { items: { 'hkcu:alpha': { blocked: 'noCommand' }, 'hkcu:notes': { blocked: 'driveMissing' }, 'hkcu:entry': { blocked: 'needsSetup' } } } }, 'Alpha', 'Notes', 'Entry');
  await expect(right(page).locator('.heed li')).toHaveText([/Alpha\.\s+Windows kennt keinen/, /Notes of the Whole Team\.\s+Sein Laufwerk/, /Entry\.\s+Es gehört dem ganzen PC/]);
  await expect(button(page, '3 Programme entfernen')).toBeDisabled();
});

test('blocked programs stay and are not sent', async ({ page }) => {
  await start(page, { preview: { items: { 'hkcu:alpha': { blocked: 'needsSetup' } } } }, 'Alpha');
  await expect(right(page)).toContainText('Dafür braucht Janitor seinen Helfer');
  await expect(button(page, '1 Programm entfernen')).toBeDisabled();
  await pick(page, 'Notes');
  await expect(right(page)).toContainText('1 Programm bleibt: Alpha.');
  await expect(button(page, '1 Programm entfernen')).toBeEnabled();
  await button(page, '1 Programm entfernen').click();
  expect(await given(page, 'startRemove')).toEqual([['hkcu:notes']]);
});

const bothOpen = { items: { 'hkcu:alpha': { running: ['alpha.exe'] }, 'hkcu:notes': { running: ['notes.exe'] } } };

test('the click that removes open programs closes them first', async ({ page }) => {
  await start(page, { holdClose: true, preview: bothOpen }, 'Alpha', 'Notes', 'Runtime');
  await expect(right(page).locator('.heed li').last()).toHaveText(/^Alpha und Notes of the Whole Team sind gerade offen\. Janitor schliesst sie zuerst/);
  const main = button(page, '3 Programme entfernen');
  const place = await main.boundingBox();
  await main.click();
  // It says so itself: a line that comes and goes would push another button under the mouse.
  const busy = button(page, 'Wird geschlossen');
  await expect(busy).toBeDisabled();
  expect(await busy.boundingBox()).toEqual(place);
  await busy.click({ force: true });
  expect([await given(page, 'closeProgram'), await given(page, 'startRemove')]).toEqual([['hkcu:alpha', 'hkcu:notes'], []]);
  for (const n of [0, 1]) await page.evaluate((i) => window.__ANSWER__(i), n);
  await expect.poll(() => given(page, 'startRemove')).toEqual([['hkcu:alpha', 'hkcu:notes', 'hkcu:runtime']]);
});

test('one that does not close is named, and nothing starts before the person knows', async ({ page }) => {
  await start(page, { closes: { 'hkcu:notes': false }, preview: bothOpen }, 'Alpha', 'Notes');
  await button(page, '2 Programme entfernen').click();
  await expect(right(page).locator('.heed li')).toHaveCount(2);
  await expect(right(page)).toContainText('Notes of the Whole Team liess sich nicht schliessen. Bitte schliess es selbst.');
  expect(await given(page, 'startRemove')).toEqual([]);
  // Whether it is closed by now or not, the next click goes on.
  await answerWith(page, { preview: { items: { 'hkcu:notes': { running: ['notes.exe'] } } } });
  await button(page, '2 Programme entfernen').click();
  await expect.poll(() => given(page, 'startRemove')).toEqual([['hkcu:alpha', 'hkcu:notes']]);
  expect((await given(page, 'closeProgram')).filter((id) => id === 'hkcu:notes')).toHaveLength(1);
});

test('nothing is closed before the person has said yes', async ({ page }) => {
  await start(page, { preview: { asksWindows: false, items: { 'hkcu:alpha': { running: ['alpha.exe'] } } } }, 'Alpha');
  await button(page, '1 Programm entfernen').click();
  await expect(right(page)).toContainText('1 Programm jetzt entfernen?');
  expect(await given(page, 'closeProgram')).toEqual([]);
  await button(page, 'Entfernen').click();
  await expect.poll(() => given(page, 'startRemove')).toEqual([['hkcu:alpha']]);
  expect(await given(page, 'closeProgram')).toEqual(['hkcu:alpha']);
});

test('whoever changes the selection while something closes starts nothing', async ({ page }) => {
  await start(page, { holdClose: true, preview: bothOpen }, 'Alpha');
  await button(page, '1 Programm entfernen').click();
  await button(page, 'Auswahl leeren').click();
  await page.evaluate(() => window.__ANSWER__(0));
  await page.waitForTimeout(100);
  expect(await given(page, 'startRemove')).toEqual([]);
});

test('the app asks itself when Windows does not', async ({ page }) => {
  await start(page, { preview: { asksWindows: false } }, 'Alpha', 'Notes');
  const main = button(page, '2 Programme entfernen');
  await main.click();
  await expect(right(page)).toContainText('2 Programme jetzt entfernen?');
  await expect(button(page, 'Abbrechen')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(main).toBeFocused();
  await main.click();
  // A changed selection needs a new question.
  await pick(page, 'Runtime');
  await expect(button(page, 'Abbrechen')).toHaveCount(0);
  await button(page, '3 Programme entfernen').click();
  expect(await given(page, 'startRemove')).toEqual([]);
  await button(page, 'Entfernen').click();
  expect(await given(page, 'startRemove')).toEqual([['hkcu:alpha', 'hkcu:notes', 'hkcu:runtime']]);
});

test('a double click does not answer the question as well', async ({ page }) => {
  await start(page, { preview: { asksWindows: false } }, 'Alpha');
  await expect(button(page, '1 Programm entfernen')).toBeEnabled();
  await button(page, '1 Programm entfernen').dblclick();
  await expect(right(page)).toContainText('1 Programm jetzt entfernen?');
  expect(await given(page, 'startRemove')).toEqual([]);
});

test('a start that is refused says why', async ({ page }) => {
  await start(page, { fail: { start: 'moon:7' } }, 'Alpha');
  await button(page, '1 Programm entfernen').click();
  await expect(right(page).getByRole('alert')).toHaveText('Es ging nicht los, es wurde nichts verändert. Grund: moon:7');
  await expect(button(page, '1 Programm entfernen')).toBeEnabled();
});

test('during a run only what it works on is locked', async ({ page }) => {
  await start(page, {}, 'Alpha');
  await button(page, '1 Programm entfernen').click();
  await send(page, 'run', sampleRun());
  await expect(right(page).getByRole('heading')).toHaveText('Alpha wird entfernt');
  await expect(right(page).getByRole('heading')).toBeFocused();
  const other = page.locator('.rows .line', { hasText: 'Notes' });
  const own = page.locator('.rows .line', { hasText: 'Alpha' });
  await own.click({ force: true });
  await expect(own.getByRole('checkbox')).toBeChecked();
  await expect(own.getByRole('checkbox')).toBeDisabled();
  await send(page, 'run', sampleRun({ phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'exit:1603' })] }));
  await expect(right(page).getByRole('heading')).toHaveText('Nichts entfernt');
  await expect(right(page)).toContainText('Der Deinstaller meldete den Fehler 1603.');
  await button(page, 'Zurück').click();
  expect(await given(page, 'answer')).toEqual(['finish']);
  await expect(right(page).getByRole('heading')).toHaveText('Alpha');
  await other.click();
  await expect(other.getByRole('checkbox')).toBeChecked();
});

test('a run that is going on is there at the start, and at the bottom of the settings', async ({ page }) => {
  await open(page, { programs, run: sampleRun() });
  await expect(right(page).getByRole('heading')).toHaveText('Alpha wird entfernt');
  await expect(right(page).locator('[aria-current="step"]')).toContainText('Alpha');
  await page.getByRole('navigation').getByRole('button', { name: 'Einstellungen' }).click();
  await expect(right(page)).toHaveCount(0);
  await expect(page.locator('#strip')).toContainText('Alpha wird entfernt');
  await send(page, 'run', null);
  await expect(page.locator('#strip')).toHaveCount(0);
});

test('every answer reaches Rust', async ({ page }) => {
  const guide = { vendor: 'Steam', button: 'Uninstall', quiet: false, window: true, covers: [] };
  await open(page, { programs, run: sampleRun({ guide }) });
  await expect(right(page).getByRole('heading')).toHaveText('Klick im Fenster von Steam auf «Uninstall»');
  await button(page, 'Fenster zeigen').click();
  await button(page, 'Nach diesem anhalten').click();
  await send(page, 'run', sampleRun({ guide: { ...guide, button: null }, pausing: true }));
  await expect(right(page).getByRole('heading')).toHaveText('Folge dem Fenster von Steam bis zum Ende');
  await expect(button(page, 'Nach diesem anhalten')).toHaveCount(0);
  await send(page, 'run', sampleRun({ guide: { ...guide, quiet: true } }));
  await expect(right(page)).toContainText('Vielleicht wartet ein Fenster auf dich.');
  await expect(right(page)).toContainText('bleibt Alpha vielleicht halb entfernt zurück');
  await button(page, 'Weiter warten').click();
  await button(page, 'Beenden und weiter').click();
  await send(page, 'run', sampleRun({ items: [runItem('Alpha', { state: 'stillThere' })] }));
  await expect(right(page).getByRole('heading')).toHaveText('Alpha ist noch da');
  for (const name of ['Nochmals öffnen', 'Überspringen', 'Hier aufhören']) await button(page, name).click();
  await send(page, 'run', sampleRun({ phase: 'askNoPoint', current: null }));
  for (const name of ['Weitermachen', 'Abbrechen']) await button(page, name).click();
  expect(await given(page, 'answer')).toEqual(['showWindow', 'pause', 'wait', 'endAndGoOn', 'again', 'skip', 'stopAll', 'goOn', 'cancel']);
});

test('an answer that does not arrive says so', async ({ page }) => {
  await open(page, { programs, run: sampleRun(), fail: { answer: 'gone' } });
  await button(page, 'Nach diesem anhalten').click();
  await expect(right(page).getByRole('alert')).toHaveText('Das hat nicht geklappt. Versuch es nochmals.');
  await expect(button(page, 'Nach diesem anhalten')).toBeEnabled();
});

test('backup, denied and nothing saved', async ({ page }) => {
  await open(page, { programs, run: sampleRun({ phase: 'backup', current: null }) });
  await expect(right(page)).toContainText('Bis sie fertig ist, wird nichts entfernt.');
  await expect(right(page).getByRole('button')).toHaveCount(0);
  for (const phase of ['denied', 'nothingSaved'] as const) {
    await send(page, 'run', sampleRun({ phase, current: null }));
    await expect(right(page)).toContainText('nichts verändert.');
    await expect(button(page, 'Zurück')).toBeVisible();
  }
});

test('one runtime alone is named, and nothing offers to keep it', async ({ page }) => {
  await start(page, {}, 'Runtime');
  await expect(right(page).getByRole('heading')).toHaveText('Runtime');
  await expect(right(page)).toContainText('Das ist eine Laufzeit.');
  await expect(right(page).locator('.steps b').last()).toHaveText('Janitor entfernt es');
  await expect(button(page, 'Laufzeiten behalten')).toHaveCount(0);
  await expect(right(page).locator('.picked')).toHaveCount(0);
  await pick(page, 'Alpha');
  await expect(button(page, 'Laufzeiten behalten')).toBeVisible();
});

test('what hangs on a program is named before it goes, and is no button', async ({ page }) => {
  await start(page, { preview: { items: { 'hkcu:alpha': { others: ['Beta Tools'] } } } }, 'Alpha');
  const line = right(page).locator('.heed li');
  await expect(line).toHaveText('Beta Tools braucht Alpha. Es verschwindet vielleicht auch oder lässt sich danach nicht mehr entfernen.');
  await expect(line.getByRole('button')).toHaveCount(0);
  await start(page, { preview: { items: { 'hkcu:alpha': { others: ['Beta Tools', 'Moon Race'] } } } }, 'Alpha');
  await expect(line).toHaveText('Beta Tools und Moon Race brauchen Alpha. Sie verschwinden vielleicht auch oder lassen sich danach nicht mehr entfernen.');
});

test('what is in the way stands above everything else', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await start(page, { preview: { neededKb: 9_000_000, freeKb: 10_000, items: { 'hkcu:alpha': { running: ['alpha.exe'] } } } }, 'Alpha', 'Notes', 'Runtime');
  await expect(right(page).locator('.body > :first-child li')).toHaveText([/1 davon ist eine Laufzeit/, /fehlt Platz/, /Alpha ist gerade offen/]);
  await expect(right(page).getByText('fehlt Platz')).toBeInViewport();
});

for (const [how, fixture] of [['waits', { hold: true }], ['failed', { fail: { preview: 'broken' } }]] as [string, Fixture][])
  test(`the runtime is named at once, also when the preview ${how}`, async ({ page }) => {
    await start(page, fixture, 'Runtime', 'Alpha');
    await expect(right(page).getByText(how === 'failed' ? 'konnte nicht prüfen' : '1 davon ist eine Laufzeit.')).toBeVisible();
    await expect(right(page)).toContainText('1 davon ist eine Laufzeit.');
    await button(page, 'Laufzeiten behalten').click();
    await expect(right(page).getByRole('heading')).toHaveText('Alpha');
  });

test('a sign shows that there is more below, until the end is reached', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await start(page, { preview: { items: { 'hkcu:alpha': { running: ['alpha.exe'] } } } }, 'Alpha', 'Notes', 'Runtime', 'Space Farm');
  const sign = () => right(page).evaluate((e) => Number(getComputedStyle(e, '::after').opacity));
  await expect(right(page).locator('.steps')).toBeVisible();
  await expect.poll(sign).toBe(1);
  await right(page).locator('.body').evaluate((e) => (e.scrollTop = e.scrollHeight));
  await expect.poll(sign).toBe(0);
  await button(page, 'Auswahl leeren').click();
  await expect.poll(sign).toBe(0);
});
