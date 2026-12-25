import { expect, test, type Page } from '@playwright/test';
import { answerWith, calls, given, open, saved, savedValue } from './helpers';
import { MODELS } from './states';

const KEY = 'sk-only-for-this-test-0123456789';
const go = (page: Page) => page.getByRole('navigation').getByRole('button', { name: 'Einstellungen' }).click();
const box = (page: Page) => page.locator('.ai');
const choose = (page: Page, name: string) => page.getByRole('radiogroup', { name: 'Eigene KI' }).getByRole('radio', { name, exact: true }).click();
const field = (page: Page) => page.getByLabel(/^API Schlüssel von/);

test('it is off until somebody chooses one, and asks nobody', async ({ page }) => {
  await open(page);
  await go(page);
  await expect(page.getByRole('radiogroup', { name: 'Eigene KI' }).getByRole('radio', { checked: true })).toHaveText('Aus');
  await expect(box(page).locator('p')).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.startsWith('ai'))).toEqual([]);
  expect(await saved(page)).toEqual([]);
});

test('Ollama offers what is installed and starts with the first', async ({ page }) => {
  await open(page, { models: MODELS });
  await go(page);
  await choose(page, 'Ollama');
  const models = page.getByRole('radiogroup', { name: 'Welches Modell soll antworten?' });
  await expect(models.getByRole('radio')).toHaveText(MODELS);
  await expect(models.getByRole('radio', { checked: true })).toHaveText('large:12b');
  expect(await savedValue(page, 'ai')).toEqual({ service: 'ollama', model: 'large:12b' });
  await models.getByRole('radio', { name: 'small:4b' }).click();
  expect(await savedValue(page, 'ai')).toEqual({ service: 'ollama', model: 'small:4b' });
  await expect(box(page)).toContainText('nichts davon geht ins Internet');
  await expect(box(page)).not.toContainText('abgerechnet');
  await choose(page, 'Aus');
  expect(await savedValue(page, 'ai')).toBeNull();
  await expect(box(page).locator('p')).toHaveCount(0);
});

test('the chosen model stays, and one that is gone is replaced', async ({ page }) => {
  await open(page, { models: MODELS, settings: { ai: { service: 'ollama', model: 'small:4b' } } });
  await go(page);
  await expect(page.getByRole('radio', { name: 'small:4b' })).toBeChecked();
  expect(await saved(page)).toEqual([]);
  await open(page, { models: ['large:12b'], settings: { ai: { service: 'ollama', model: 'small:4b' } } });
  await go(page);
  await expect(box(page)).toContainText('Es antwortet das Modell large:12b.');
  expect(await savedValue(page, 'ai')).toEqual({ service: 'ollama', model: 'large:12b' });
});

test('without Ollama it says what to do and looks again', async ({ page }) => {
  await open(page, { fail: { aiModels: 'notRunning' } });
  await go(page);
  await choose(page, 'Ollama');
  await expect(box(page).getByRole('status')).toContainText('Ollama läuft auf diesem PC nicht. Starte es');
  await answerWith(page, { fail: {}, models: [] });
  await box(page).getByRole('button', { name: 'Nochmals suchen' }).click();
  await expect(box(page).getByRole('status')).toContainText('Ollama hat kein Modell, das antworten kann.');
  await answerWith(page, { models: ['small:4b'] });
  await box(page).getByRole('button', { name: 'Nochmals suchen' }).click();
  await expect(box(page)).toContainText('Es antwortet das Modell small:4b.');
});

test('a key goes to Windows once and never comes back', async ({ page }) => {
  await open(page);
  await go(page);
  await choose(page, 'Claude');
  await expect(field(page)).toHaveAttribute('type', 'password');
  await expect(box(page)).toContainText('platform.claude.com');
  await expect(box(page)).toContainText('Ein normales Abo wie Claude Pro deckt das nicht ab.');
  const save = box(page).getByRole('button', { name: 'Speichern' });
  await expect(save).toHaveAttribute('aria-disabled', 'true');
  await save.click({ force: true });
  expect(await given(page, 'aiSaveKey')).toEqual([]);
  await field(page).fill(`  ${KEY} `);
  await save.click();
  await expect(box(page)).toContainText('Schlüssel gespeichert');
  await expect(field(page)).toHaveCount(0);
  expect(await given(page, 'aiSaveKey')).toEqual([['claude', KEY.length]]);
  // Neither on the page nor in what is saved.
  expect(await page.content()).not.toContain(KEY);
  expect(JSON.stringify(await page.evaluate(() => window.__CALLS__))).not.toContain(KEY);
  expect(await savedValue(page, 'ai')).toEqual({ service: 'claude', model: null });
});

test('a key is deleted after a question', async ({ page }) => {
  await open(page, { keys: ['chatGpt'], settings: { ai: { service: 'chatGpt', model: null } } });
  await go(page);
  await box(page).getByRole('button', { name: 'Löschen' }).click();
  await expect(box(page)).toContainText('Schlüssel löschen? Danach erklärt ChatGPT nichts mehr');
  await box(page).getByRole('button', { name: 'Abbrechen' }).click();
  expect(await given(page, 'aiDeleteKey')).toEqual([]);
  await box(page).getByRole('button', { name: 'Löschen' }).click();
  await box(page).getByRole('button', { name: 'Löschen' }).click();
  await expect(field(page)).toBeFocused();
  expect(await given(page, 'aiDeleteKey')).toEqual(['chatGpt']);
});

test('what cannot be a key stays in the field with a reason', async ({ page }) => {
  await open(page, { fail: { aiSaveKey: 'key', aiDeleteKey: 'key' } });
  await go(page);
  await choose(page, 'ChatGPT');
  await field(page).fill('half a page');
  await page.keyboard.press('Enter');
  await expect(box(page).getByRole('alert')).toContainText('nicht als Schlüssel speichern');
  await expect(field(page)).toHaveValue('half a page');
  // Another service starts without it.
  await choose(page, 'Claude');
  await expect(field(page)).toHaveValue('');
  await expect(box(page).getByRole('alert')).toHaveCount(0);
});

test('a late answer of Ollama changes nothing for the next choice', async ({ page }) => {
  await open(page, { stuck: ['aiModels'] });
  await go(page);
  await choose(page, 'Ollama');
  await expect(box(page).getByRole('status')).toHaveText('Janitor sieht nach, welche Modelle Ollama hat.');
  await choose(page, 'Claude');
  await expect(field(page)).toBeVisible();
  expect(await savedValue(page, 'ai')).toEqual({ service: 'claude', model: null });
});
