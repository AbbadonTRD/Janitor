import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, savedValue, send } from './helpers';
import { runItem, sampleRun, sampleUpdate } from './samples';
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
