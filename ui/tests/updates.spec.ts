import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, savedValue, send } from './helpers';
import { runItem, sampleManager, sampleRun, sampleUpdate } from './samples';
import { programs } from './states';

const DONE = { stage: 'done', done: 0, total: 0, milliseconds: 900 } as const;
const right = (page: Page) => page.getByRole('complementary');
const entry = (page: Page) => page.getByRole('navigation').getByRole('button', { name: /Updates/ });
const box = (page: Page, name: string) => page.locator('.rows .line', { hasText: name }).getByRole('checkbox');
const updates = [
  sampleUpdate('Alpha', { program: 'hkcu:alpha', running: ['Alpha'] }),
  sampleUpdate('Beta'),
  sampleUpdate('Gamma', { unknownVersion: true, from: 'Unknown' }),
];

test('updates are looked for by themselves once the list is read', async ({ page }) => {
  await open(page, { programs, updates });
  expect(await given(page, 'updates')).toHaveLength(0);
  await expect(entry(page)).toHaveText('Updates');
  await send(page, 'reading', DONE);
  await expect(entry(page)).toHaveText('Updates 2', { useInnerText: false, ignoreCase: false });
  await entry(page).click();
  expect(await given(page, 'updates')).toHaveLength(1);
});

test('updates do not wait until every folder is measured', async ({ page }) => {
  await open(page, { programs, updates });
  const step = (stage: 'registry' | 'icons' | 'sizes', done = 0) => send(page, 'reading', { stage, done, total: 40, milliseconds: 100 });
  await entry(page).click();
  await expect(page.locator('.bar')).toContainText('Janitor sucht nach Updates');
  await step('registry');
  await step('icons');
  expect(await given(page, 'updates')).toHaveLength(0);
  for (const done of [0, 1, 2]) await step('sizes', done);
  await expect(entry(page)).toHaveText('Updates 2', { useInnerText: false, ignoreCase: false });
  await send(page, 'reading', DONE);
  await expect(page.locator('.bar')).toContainText('Geprüft um');
  expect(await given(page, 'updates')).toHaveLength(1);
  // After a run everything is read again, and winget is asked again.
  await step('registry');
  await send(page, 'reading', DONE);
  expect(await given(page, 'updates')).toHaveLength(2);
});

test('all known ones are chosen, what is taken out stays out', async ({ page }) => {
  await open(page, { programs, updates, settings: { offUpdates: ['Sample.Beta'] } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await expect(box(page, 'Alpha')).toBeChecked();
  await expect(box(page, 'Beta')).not.toBeChecked();
  await expect(box(page, 'Gamma')).not.toBeChecked();
  await expect(page.locator('.rows .line', { hasText: 'Alpha' })).toContainText('ist gerade offen');
  await expect(page.locator('.rows .line', { hasText: 'Beta' })).toContainText('5.1 auf 5.2');
  await box(page, 'Alpha').click();
  expect(await savedValue(page, 'offUpdates')).toEqual(['Sample.Beta', 'Sample.Alpha']);
  await expect(right(page).getByRole('heading')).toHaveText('Nichts ausgewählt');
  await expect(right(page).getByRole('button')).toHaveCount(0);
  await box(page, 'Beta').click();
  expect(await savedValue(page, 'offUpdates')).toEqual(['Sample.Alpha']);
  // An unknown one only counts for now.
  await box(page, 'Gamma').click();
  expect(await savedValue(page, 'offUpdates')).toEqual(['Sample.Alpha']);
  await right(page).getByRole('button', { name: '2 Apps aktualisieren' }).click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Beta', 'Sample.Gamma']]);
});

test('a refused start says why', async ({ page }) => {
  await open(page, { updates, fail: { start: 'busy' } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await right(page).getByRole('button', { name: /aktualisieren/ }).click();
  await expect(right(page).getByRole('alert')).toContainText('Janitor ist noch mit etwas anderem beschäftigt.');
});

test('a failure is never taken for up to date', async ({ page }) => {
  await open(page, { fail: { updates: 'offline' } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  const main = page.getByRole('main');
  await expect(main).toContainText('Die Updates liessen sich nicht lesen.');
  await expect(main).not.toContainText('Alles ist aktuell');
  await answerWith(page, { fail: {}, updates: [] });
  await main.getByRole('button', { name: 'Nochmals versuchen' }).click();
  await expect(main).toContainText('Alles ist aktuell.');
  await expect(main).toContainText(/Geprüft um \d\d:\d\d/);
  await answerWith(page, { fail: { updates: 'offline' } });
  await main.getByRole('button', { name: 'Nochmals suchen' }).click();
  await expect(main).toContainText('Die Updates liessen sich nicht lesen.');
  await expect(main).not.toContainText('Alles ist aktuell');
});

test('what is being updated cannot be chosen', async ({ page }) => {
  await open(page, { updates, run: sampleRun({ kind: 'update', items: [runItem('Alpha', { id: 'Sample.Alpha', state: 'running' })] }) });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await box(page, 'Alpha').click({ force: true });
  await expect(box(page, 'Alpha')).toBeChecked();
  await expect(box(page, 'Alpha')).toBeDisabled();
  await expect(page.locator('#strip')).toContainText('Alpha wird aktualisiert');
});

test('select all takes as many as the left column counts, unknown versions have their own', async ({ page }) => {
  await open(page, { programs, updates: [...updates, sampleUpdate('Delta', { unknownVersion: true, from: 'Unknown' })], settings: { language: 'en', offUpdates: ['Sample.Alpha', 'Sample.Beta'] } });
  await send(page, 'reading', DONE);
  await expect(entry(page)).toHaveText('Updates 2');
  await entry(page).click();
  const top = page.getByRole('main').locator('.bar');
  await top.getByRole('button', { name: 'Select all' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('2 updates selected');
  const own = page.locator('.rows .part');
  await own.getByRole('button', { name: 'Select all' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('4 updates selected');
  await own.getByRole('button', { name: 'Deselect all' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('2 updates selected');
  await own.getByRole('button', { name: 'Select all' }).click();
  await top.getByRole('button', { name: 'Deselect all' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Nothing selected');
});

const others = {
  managers: ['npm', 'pip', 'uv'].map((key) => sampleManager(key, { there: true, on: true })),
  managerUpdates: {
    npm: [sampleUpdate('eslint', { id: 'npm:eslint', source: 'npm', program: null, scope: 'user' })],
    pip: ['numpy', 'requests'].map((name) => sampleUpdate(name, { id: `pip:${name}`, source: 'pip', program: null, scope: 'user' })),
  },
};
const line = (page: Page, id: string) => page.locator(`.line[data-id="${id}"]`);

test('all package managers share one list, and each line says where it comes from', async ({ page }) => {
  await open(page, { programs, updates, ...others, settings: { language: 'en' } });
  await send(page, 'reading', DONE);
  await expect(entry(page)).toHaveText('Updates 3');
  await entry(page).click();
  await expect(line(page, 'Sample.Alpha')).toContainText('winget');
  await expect(line(page, 'npm:eslint')).toContainText('npm');
  await expect(right(page).getByRole('heading')).toHaveText('3 updates selected');
  const from = page.getByRole('group', { name: 'Source' });
  await expect(from.getByRole('button')).toHaveText(['All 6', 'winget 3', 'npm 1', 'pip 2']);
  await from.getByRole('button', { name: 'npm' }).click();
  await expect(page.locator('.rows .line')).toHaveCount(1);
  // What is not in sight is chosen all the same, the right column says so.
  await expect(right(page).getByRole('heading')).toHaveText('3 updates selected');
  await right(page).getByRole('button', { name: 'Update 3 apps' }).click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Alpha', 'Sample.Beta', 'npm:eslint']]);
});

test('updates of pip are never chosen by themselves, and the page says why', async ({ page }) => {
  await open(page, { programs, updates: [], ...others, settings: { language: 'en' } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  const own = page.locator('.rows .part');
  await expect(own).toContainText('With pip, programs share their parts.');
  await expect(line(page, 'pip:numpy').getByRole('checkbox')).not.toBeChecked();
  await page.getByRole('main').locator('.bar').getByRole('button', { name: 'Deselect all' }).click();
  await page.getByRole('main').locator('.bar').getByRole('button', { name: 'Select all' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('1 update selected');
  await line(page, 'pip:numpy').click();
  await expect(right(page).getByRole('heading')).toHaveText('2 updates selected');
  expect(await savedValue(page, 'offUpdates')).toEqual([]);
  // Nobody has to be asked for these.
  await expect(right(page)).not.toContainText('Windows');
});

test('those that answer do not wait for the others, and those that do not are named', async ({ page }) => {
  await open(page, { programs, stuck: ['updates'], ...others, settings: { language: 'en' } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await expect(line(page, 'npm:eslint')).toBeVisible();
  await expect(page.locator('.bar')).toContainText('Janitor is looking for updates');
});

test('up to date is only said of those that answered', async ({ page }) => {
  await open(page, { programs, updates: [], managers: others.managers, silent: { uv: 'slow' }, settings: { language: 'en' } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await expect(page.locator('.rows')).toContainText('No answer from uv. Everything else is up to date.');
  await answerWith(page, { silent: {} });
  await page.getByRole('main').getByRole('button', { name: 'Check again' }).click();
  await expect(page.locator('.rows')).toHaveText('Everything is up to date.');
});

test('Deselect all is only there if it does something', async ({ page }) => {
  await open(page, { settings: { language: 'en' }, updates: [sampleUpdate('Alpha')], managers: [sampleManager('pip', { there: true, on: true })], managerUpdates: { pip: [sampleUpdate('numpy', { id: 'pip:numpy', source: 'pip', program: null })] } });
  await send(page, 'reading', DONE);
  await entry(page).click();
  const none = page.locator('.bar').getByRole('button', { name: 'Deselect all' });
  await expect(none).toBeVisible();
  await page.getByRole('group', { name: 'Source' }).getByRole('button', { name: /^pip/ }).click();
  await expect(none).toHaveCount(0);
});

test('nobody says that there is nothing to do while one is still thinking', async ({ page }) => {
  await open(page, { settings: { language: 'en' }, updates: [], managers: [sampleManager('npm', { there: true, on: true })], stuck: ['managerUpdates npm'] });
  await send(page, 'reading', DONE);
  await entry(page).click();
  await page.waitForTimeout(300);
  await expect(right(page)).not.toContainText('nothing to do');
});
