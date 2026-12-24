import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open } from './helpers';
import { runItem, sampleBackup, sampleRun, savedProgram } from './samples';

const right = (page: Page) => page.getByRole('complementary');
const go = (page: Page) => page.getByRole('navigation').getByRole('button', { name: 'Verlauf' }).click();
const entries = (page: Page) => page.locator('.entry');
const history = [
  sampleRun({ id: 1, at: '2026-12-20T09:05:00', phase: 'done', current: null, items: [runItem('Alpha', { state: 'done' }), runItem('Beta', { state: 'done' })], backup: 1, alsoGone: ['Gamma'] }),
  sampleRun({ id: 2, kind: 'update', at: '2026-12-21T09:05:00', phase: 'done', current: null, items: [runItem('Webber', { state: 'done', from: '5.1', to: '5.2' })], backup: null }),
];
const backups = [sampleBackup({ at: history[0]!.at, programs: [savedProgram('Alpha'), savedProgram('Beta 2.1', { id: 'hkcu:beta', installed: false })] })];

test('newest first, one is shown on the right', async ({ page }) => {
  await open(page, { history, backups });
  await go(page);
  await expect(entries(page).locator('b')).toHaveText(['1 Update installiert', '2 Programme entfernt']);
  await expect(page.locator('.entry[aria-pressed="true"]')).toHaveCount(1);
  await expect(right(page)).toContainText('5.1 auf 5.2');
  await expect(right(page).getByRole('button')).toHaveCount(0);
  await entries(page).nth(1).click();
  await expect(right(page).getByRole('heading')).toHaveText('2 Programme entfernt');
  await expect(right(page)).toContainText('20.12.2026, 09:05');
  await expect(right(page)).toContainText('Gamma');
  await expect(right(page)).toContainText('Sie bleibt bis 19.01.2027.');
});

test('puts settings back, one program at a time', async ({ page }) => {
  await open(page, { history: [history[0]!], backups });
  await go(page);
  await answerWith(page, { backups: [{ ...backups[0]!, programs: [savedProgram('Alpha', { restored: true }), backups[0]!.programs[1]!] }] });
  await right(page).getByRole('button', { name: 'Einstellungen von Alpha zurücklegen' }).click();
  await expect(right(page)).toContainText('Einstellungen sind zurück.');
  expect(await given(page, 'restore')).toEqual([[1, 'hkcu:alpha']]);
  await expect(right(page).getByRole('heading')).toBeFocused();
});

test('what is not installed leads to the apps', async ({ page }) => {
  await open(page, { history: [history[0]!], backups });
  await go(page);
  await expect(right(page)).toContainText('Installier es zuerst wieder.');
  await right(page).getByRole('button', { name: /unter Apps installieren suchen/ }).click();
  await expect(page.getByRole('searchbox', { name: 'Apps suchen' })).toHaveValue('Beta');
});

test('a backup only goes after a question', async ({ page }) => {
  await open(page, { history: [history[0]!], backups });
  await go(page);
  await right(page).getByRole('button', { name: 'Sicherung löschen' }).click();
  await expect(right(page).getByRole('button', { name: 'Abbrechen' })).toBeFocused();
  expect(await given(page, 'delete')).toEqual([]);
  await answerWith(page, { backups: [] });
  await right(page).getByRole('button', { name: 'Endgültig löschen' }).click();
  await expect(right(page).getByRole('button')).toHaveCount(0);
  expect(await given(page, 'delete')).toEqual([1]);
  await expect(entries(page)).toHaveCount(1);
});

test('what does not work is said', async ({ page }) => {
  await open(page, { history: [history[0]!], backups, fail: { restore: 'busy', delete: 'busy' } });
  await go(page);
  await right(page).getByRole('button', { name: /von Alpha zurücklegen/ }).click();
  await expect(right(page).getByRole('alert')).toContainText('Janitor ist noch mit etwas anderem beschäftigt.');
  await right(page).getByRole('button', { name: 'Sicherung löschen' }).click();
  await right(page).getByRole('button', { name: 'Endgültig löschen' }).click();
  await expect(right(page).getByRole('alert')).toContainText('Die Sicherung liess sich nicht löschen.');
  await answerWith(page, { fail: { history: 'broken' } });
  await page.getByRole('navigation').getByRole('button', { name: /Alle/ }).click();
  await go(page);
  await expect(page.getByRole('main')).toContainText('Der Verlauf liess sich nicht lesen.');
});
