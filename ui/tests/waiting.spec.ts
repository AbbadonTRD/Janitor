import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, send } from './helpers';
import { runItem, sampleBackup, sampleRun, sampleUpdate, savedProgram } from './samples';
import { catalog, programs } from './states';

const right = (page: Page) => page.getByRole('complementary');
const strip = (page: Page) => page.locator('#strip');
const goTo = (page: Page, name: RegExp) => page.getByRole('navigation').getByRole('button', { name }).click();
const row = (page: Page, name: string) => page.locator('.rows .line', { hasText: name });
const updates = ['Alpha', 'Beta', 'Gamma'].map((name) => sampleUpdate(name));
const item = (name: string, more = {}) => runItem(name, { id: `Sample.${name}`, state: 'running', ...more });
const run = sampleRun({ kind: 'update', items: [item('Alpha')] });
const over = (state: 'done' | 'failed', note: string | null = null) => sampleRun({ kind: 'update', phase: 'done', current: null, items: [item('Alpha', { state, note })] });
const en = { language: 'en' } as const;

test('a question of Windows is announced at once, wherever the person is', async ({ page }) => {
  await open(page, { programs, run, settings: en });
  await goTo(page, /History/);
  await expect(right(page)).not.toContainText('Updating Alpha');
  await send(page, 'outside', { asks: { file: 'alpha-setup.exe' }, others: false });
  await expect(right(page).getByRole('heading')).toHaveText('Click “Ja” in the Windows window');
  await expect(right(page)).toContainText('It is about alpha-setup.exe.');
  // Said once is enough, and where to look only matters if the button does not help.
  await expect(right(page)).not.toContainText('taskbar');
  await expect(right(page)).not.toContainText('Windows is waiting for your yes');
  await right(page).getByRole('button', { name: 'Show the question' }).click();
  expect(await given(page, 'answer')).toEqual(['showQuestion']);
  // Nobody claims any more that there is nothing to do.
  await expect(right(page)).not.toContainText("don't have to do anything");
  await send(page, 'outside', { asks: null, others: false });
  await expect(right(page).getByRole('heading')).toHaveText('Updating Alpha');
});

test('a question that Windows keeps in the back is not passed over in silence', async ({ page }) => {
  await open(page, { programs, run, settings: en, fail: { answer: 'hidden' } });
  await send(page, 'outside', { asks: { file: null }, others: false });
  await right(page).getByRole('button', { name: 'Show the question' }).click();
  await expect(right(page).getByRole('alert')).toHaveText('Windows keeps the question in the back. At the bottom of the screen, in the taskbar, a grey square blinks. Click it.');
  await send(page, 'outside', { asks: null, others: false });
  await expect(right(page).getByRole('alert')).toHaveCount(0);
});

test('says for sure that Windows asks once, if it is sure', async ({ page }) => {
  const sure = (asksOnce: boolean) => sampleUpdate(asksOnce ? 'Alpha' : 'Beta', { asksOnce });
  await open(page, { programs, updates: [sure(true), sure(false)], settings: en });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 900 });
  await goTo(page, /Updates/);
  await expect(right(page)).toContainText('Windows may ask for permission.');
  await row(page, 'Beta').getByRole('checkbox').click();
  await expect(right(page)).toContainText('Windows asks once.');
});

test('a single one can be cancelled, and only a working installer asks back', async ({ page }) => {
  await open(page, { programs, run: { ...run, live: { step: 'downloading', doneKb: 1, totalKb: 9 } }, settings: en });
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  expect(await given(page, 'answer')).toEqual(['cancel']);
  await send(page, 'run', { ...run, live: { step: 'installing', doneKb: 9, totalKb: 9 } });
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(right(page)).toContainText('it may be incomplete');
  await right(page).getByRole('button', { name: 'Let it go on' }).click();
  expect(await given(page, 'answer')).toEqual(['cancel']);
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  await right(page).getByRole('button', { name: 'Cancel anyway' }).click();
  expect(await given(page, 'answer')).toEqual(['cancel', 'cancel']);
});

for (const width of [1240, 720])
  test(`everything else stays usable, and a line at the bottom tells what happens: ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 780 });
    await open(page, { programs, run: { ...run, live: { step: 'downloading', doneKb: 2048, totalKb: 8192 } }, settings: en });
    await expect(strip(page)).toHaveCount(0);
    await row(page, 'Notes').click();
    await expect(row(page, 'Notes').getByRole('checkbox')).toBeChecked();
    await expect(right(page).getByRole('heading')).toHaveText('Notes of the Whole Team');
    await expect(strip(page)).toContainText('Updating Alpha');
    await expect(strip(page)).toContainText('Downloading');
    await expect(strip(page)).toContainText('2 MB of 8 MB');
    // Nothing lies over anything else.
    const [bar, middle] = [(await strip(page).boundingBox())!, (await page.locator('#middle').boundingBox())!];
    expect(middle.y + middle.height).toBeLessThanOrEqual(bar.y + 0.5);
    expect(bar.y + bar.height).toBeCloseTo(780, 0);
    await strip(page).getByRole('button', { name: 'View' }).click();
    await expect(right(page).getByRole('heading')).toHaveText('Updating Alpha');
    await expect(strip(page)).toHaveCount(0);
  });

test('what is started meanwhile waits for its turn and then begins by itself', async ({ page }) => {
  await open(page, { programs, updates, run, settings: en });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await goTo(page, /Updates/);
  // The one that is being updated is left out.
  await expect(row(page, 'Alpha').getByRole('checkbox')).toBeDisabled();
  await row(page, 'Beta').click();
  await expect(right(page)).toContainText('Starts by itself as soon as');
  await right(page).getByRole('button', { name: 'Update 1 app' }).click();
  expect(await given(page, 'startUpdate')).toEqual([]);
  await expect(right(page)).toContainText('Then update 1 app');
  await goTo(page, /History/);
  await expect(strip(page)).toContainText('1 more run is waiting');
  await goTo(page, /Updates/);
  await expect(row(page, 'Gamma').getByRole('checkbox')).toBeDisabled();
  await send(page, 'run', over('done'));
  await expect.poll(() => given(page, 'startUpdate')).toEqual([['Sample.Gamma']]);
});

test('a failure is not wiped away by the next one', async ({ page }) => {
  await open(page, { programs, updates, run, settings: en });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await goTo(page, /Updates/);
  await row(page, 'Beta').click();
  await right(page).getByRole('button', { name: 'Update 1 app' }).click();
  await expect(right(page)).toContainText('Then update 1 app');
  await send(page, 'run', over('failed', 'needsOther'));
  await expect(right(page)).toContainText('It needs another program');
  expect(await given(page, 'startUpdate')).toEqual([]);
  await right(page).getByRole('button', { name: 'Go on with the next' }).click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Gamma']]);
});

test('a waiting one that does not start says so on its page and blocks nothing', async ({ page }) => {
  await open(page, { programs, updates, run, settings: en });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await goTo(page, /Updates/);
  await right(page).getByRole('button', { name: 'Update 2 apps' }).click();
  await goTo(page, /History/);
  await answerWith(page, { run: null, fail: { start: 'moon:7' } });
  await send(page, 'run', over('done'));
  await expect(right(page).getByRole('alert')).toContainText('moon:7');
  await expect(row(page, 'Beta').getByRole('checkbox')).toBeEnabled();
});

test('a waiting one can be taken back', async ({ page }) => {
  await open(page, { programs, updates, run, settings: en });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await goTo(page, /Updates/);
  await right(page).getByRole('button', { name: 'Update 2 apps' }).click();
  await right(page).getByRole('button', { name: 'Never mind' }).click();
  await expect(right(page)).not.toContainText('Then update');
  await send(page, 'run', over('done'));
  expect(await given(page, 'startUpdate')).toEqual([]);
});

test('what failed can be tried again', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await open(page, { programs, updates, run: over('failed', 'offline'), settings: en });
  // Both ways out are there and none lies over the other.
  const [more, back] = [(await right(page).getByRole('button', { name: 'Try again' }).boundingBox())!, (await right(page).getByRole('button', { name: 'Back' }).boundingBox())!];
  expect(more.y + more.height <= back.y || more.x + more.width <= back.x || back.x + back.width <= more.x).toBe(true);
  await right(page).getByRole('button', { name: 'Try again' }).click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Alpha']]);
});

test('an installation that failed is tried again in a window that speaks the language of the person', async ({ page }) => {
  await open(page, { programs, catalog, run: { ...over('failed', 'offline'), kind: 'install' }, settings: en });
  await right(page).getByRole('button', { name: 'Try again' }).click();
  const [call] = await page.evaluate(() => window.__CALLS__.filter(([name]) => name === 'startInstall'));
  expect(call).toEqual(['startInstall', ['Sample.Alpha'], expect.objectContaining({ title: 'Janitor is installing apps' })]);
});

test('a result the person did not watch stays until it was seen', async ({ page }) => {
  await open(page, { programs, run, settings: en });
  await row(page, 'Notes').click();
  await send(page, 'run', over('failed', 'installer'));
  await row(page, 'Space Farm').click();
  await expect(strip(page)).toContainText('Nothing updated');
  await strip(page).getByRole('button', { name: 'View' }).click();
  await expect(right(page)).toContainText('stopped with an error');
  await right(page).getByRole('button', { name: 'Back' }).click();
  await expect(strip(page)).toHaveCount(0);
  await expect(right(page).getByRole('heading')).toHaveText('2 programs selected');
});

test('the history and the apps can be read during a run, only changing them waits', async ({ page }) => {
  const alpha = runItem('Alpha', { state: 'done' });
  const old = sampleRun({ id: 7, phase: 'done', current: null, items: [alpha], backup: 7 });
  await open(page, { programs, catalog, run, history: [run, old], backups: [sampleBackup({ id: 7, programs: [savedProgram('Alpha')] })], settings: en });
  await goTo(page, /History/);
  // The one that goes on is at the bottom, it is no history yet.
  await expect(page.locator('.entry')).toHaveCount(1);
  await expect(right(page).getByRole('button', { name: 'Delete backup' })).toBeDisabled();
  await expect(right(page).locator('.link')).toBeDisabled();
  await goTo(page, /Install apps/);
  await expect(page.locator('.tile').first()).toBeVisible();
  expect(await given(page, 'catalog')).toHaveLength(1);
});

test('trying again keeps the result in view until it begins', async ({ page }) => {
  await open(page, { programs, updates, run: over('failed', 'offline'), stuck: ['start'], settings: en });
  await right(page).getByRole('button', { name: 'Try again' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Nothing updated');
  await expect(right(page).getByRole('button', { name: 'Try again' })).toBeDisabled();
  await expect(right(page)).toContainText('Starting');
});

test('closing in the middle asks first', async ({ page }) => {
  await open(page, { programs, run, settings: en });
  await goTo(page, /History/);
  await send(page, 'closing', undefined);
  await expect(right(page).getByRole('heading')).toHaveText('Janitor is not finished yet');
  await right(page).getByRole('button', { name: 'Keep it open' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Updating Alpha');
  await send(page, 'closing', undefined);
  await right(page).getByRole('button', { name: 'Cancel and close' }).click();
  const calls = await page.evaluate(() => window.__CALLS__.map(([name]) => name).filter((n) => n === 'stay' || n === 'leave'));
  expect(calls).toEqual(['stay', 'leave']);
});

test('the line turns to the next step like a cube, and only then', async ({ page }) => {
  await open(page, { programs, run, settings: en });
  const flip = right(page).locator('.flip');
  await expect(flip).toHaveText('Starting winget');
  const live = (step: 'downloading' | 'installing', doneKb: number) => ({ ...run, live: { step, doneKb, totalKb: 9 } });
  await send(page, 'run', live('downloading', 1));
  // For a moment both sides are there: the old one turns away over the top.
  await expect(flip.locator('span')).toHaveCount(2);
  await expect(flip.locator('span')).toHaveCount(1);
  await expect(flip).toHaveText('Downloading');
  await page.evaluate(() => {
    const seen: number[] = [];
    (window as unknown as { turns: number[] }).turns = seen;
    new MutationObserver((all) => seen.push(all.length)).observe(document.querySelector('#right .flip')!, { childList: true });
  });
  await send(page, 'run', live('downloading', 5));
  await expect(right(page).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '56');
  expect(await page.evaluate(() => (window as unknown as { turns: number[] }).turns.length)).toBe(0);
});

test('less motion means no turning', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, { programs, run, settings: en });
  await send(page, 'run', { ...run, live: { step: 'installing', doneKb: 0, totalKb: 0 } });
  await expect(right(page).locator('.flip span')).toHaveCount(1, { timeout: 150 });
  await answerWith(page, {});
});
