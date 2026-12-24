import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open } from './helpers';
import { sampleJunk } from './samples';

const right = (page: Page) => page.getByRole('complementary');
const row = (page: Page, name: string) => page.locator('.entry', { hasText: name });
const box = (page: Page, name: string) => row(page, name).getByRole('checkbox');
const go = (page: Page) => page.getByRole('navigation').getByRole('button', { name: 'Platz schaffen' }).click();
// Even if Rust said otherwise, the recycle bin is never chosen beforehand.
const junk = [sampleJunk('temp', { kb: 1024 * 1024 }), sampleJunk('shaders'), sampleJunk('bin', { usual: true }), sampleJunk('crashes', { kb: 0, files: 0 })];

test('chooses the usual ones, never the recycle bin', async ({ page }) => {
  await open(page, { junk });
  expect(await given(page, 'junk')).toHaveLength(0);
  await go(page);
  await expect(box(page, 'Temporäre Dateien')).toBeChecked();
  await expect(box(page, 'Shader von Spielen')).not.toBeChecked();
  await expect(box(page, 'Papierkorb')).not.toBeChecked();
  await expect(row(page, 'Absturzberichte')).toHaveCount(0);
  await expect(right(page).getByRole('heading')).toHaveText('1.0 GB ausgewählt');
  await box(page, 'Papierkorb').click();
  await expect(right(page).getByRole('heading')).toHaveText('1.5 GB ausgewählt');
  await expect(right(page)).toContainText('Der Papierkorb ist dabei.');
});

test('asks before it deletes, then says what happened', async ({ page }) => {
  await open(page, { junk, cleaned: { kb: 900 * 1024, files: 30, kept: 2 } });
  await go(page);
  const main = right(page).getByRole('button', { name: '1.0 GB freigeben' });
  await main.click();
  await expect(right(page)).toContainText('Das lässt sich nicht rückgängig machen.');
  await expect(right(page).getByRole('button', { name: 'Abbrechen' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(main).toBeFocused();
  expect(await given(page, 'clean')).toEqual([]);
  // A double click is no answer.
  await main.dblclick();
  await expect(right(page).getByRole('group')).toBeVisible();
  expect(await given(page, 'clean')).toEqual([]);
  await answerWith(page, { junk: [junk[2]!] });
  await right(page).getByRole('button', { name: 'Freigeben', exact: true }).click();
  await expect(right(page).getByRole('heading')).toHaveText('900 MB sind frei');
  await expect(right(page).getByRole('heading')).toBeFocused();
  await expect(right(page)).toContainText('2 Dateien blieben, sie sind gerade in Gebrauch.');
  expect(await given(page, 'clean')).toEqual([['temp']]);
  await expect(row(page, 'Temporäre Dateien')).toHaveCount(0);
  await right(page).getByRole('button', { name: 'Zurück' }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Nichts ausgewählt');
});

test('another choice takes the question back', async ({ page }) => {
  await open(page, { junk });
  await go(page);
  await right(page).getByRole('button', { name: /freigeben/ }).click();
  await box(page, 'Papierkorb').click();
  await expect(right(page).getByRole('group')).toHaveCount(0);
});

test('busy and failed are said', async ({ page }) => {
  await open(page, { junk, fail: { clean: 'busy' } });
  await go(page);
  await right(page).getByRole('button', { name: /freigeben/ }).click();
  await right(page).getByRole('button', { name: 'Freigeben', exact: true }).click();
  await expect(right(page).getByRole('alert')).toContainText('Janitor ist noch mit etwas anderem beschäftigt.');
  await expect(box(page, 'Temporäre Dateien')).toBeChecked();
  await answerWith(page, { fail: { junk: 'folders' } });
  await page.getByRole('navigation').getByRole('button', { name: /Alle/ }).click();
  await go(page);
  await expect(page.getByRole('main')).toContainText('Das liess sich nicht nachsehen.');
  await answerWith(page, { fail: {}, junk: [] });
  await page.getByRole('button', { name: 'Nochmals versuchen' }).click();
  await expect(page.getByRole('main')).toContainText('Hier gibt es nichts aufzuräumen.');
});
