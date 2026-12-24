import { expect, test, type Page } from '@playwright/test';
import { tones } from '../src/lib/color.ts';
import { open, saved, savedValue } from './helpers';

const go = (page: Page, name: string | RegExp = 'Einstellungen') => page.getByRole('navigation').getByRole('button', { name }).click();
const accent = (page: Page) => page.evaluate(() => document.documentElement.style.getPropertyValue('--accent'));

test('the language holds everywhere at once', async ({ page }) => {
  await open(page);
  await go(page);
  for (const [name, heading, lang] of [['Français', 'Paramètres', 'fr'], ['Italiano', 'Impostazioni', 'it'], ['English', 'Settings', 'en'], ['Deutsch', 'Einstellungen', 'de']] as const) {
    await page.getByRole('radio', { name }).click();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(heading);
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
  }
});

test('the first start follows Windows', async ({ page }) => {
  await open(page, { displayLanguage: 'it-CH', settings: { language: null } });
  await expect(page.getByRole('navigation')).toContainText('Tutti i programmi');
  await open(page, { displayLanguage: 'pt-PT', settings: { language: null } });
  await expect(page.getByRole('navigation')).toContainText('All programs');
});

test('everything is saved', async ({ page }) => {
  await open(page);
  await go(page);
  await page.getByRole('radio', { name: 'English' }).click();
  await page.getByRole('radio', { name: 'Light', exact: true }).click();
  await page.getByRole('radio', { name: 'Teal' }).click();
  await page.getByRole('radio', { name: 'Your own color' }).click();
  await page.getByRole('textbox', { name: 'Color code' }).fill('#336699');
  expect(await savedValue(page, 'customColor')).toBe('#336699');
  expect(await accent(page)).toBe(tones('custom', '#336699', false).accent);
  await page.getByRole('button', { name: 'Reset sizes' }).click();
  expect(await saved(page)).toEqual(['language', 'brightness', 'color', 'color', 'customColor', 'panes', 'columns', 'window']);
  expect(await savedValue(page, 'window')).toBeNull();
});

test('a wrong color code changes nothing and does not stay', async ({ page }) => {
  await open(page, { settings: { color: 'custom', customColor: '#336699' } });
  await go(page);
  const code = page.getByRole('textbox', { name: 'Farbcode' });
  await code.fill('#33');
  expect(await saved(page)).toEqual([]);
  await code.blur();
  await expect(code).toHaveValue('#336699');
});

test('sliders reach any color and are saved once at the end', async ({ page }) => {
  await open(page, { settings: { color: 'custom', customColor: '#ff0000' } });
  await go(page);
  const hue = page.getByRole('slider', { name: 'Farbton' });
  const box = (await hue.boundingBox())!;
  await page.mouse.move(box.x + 12, box.y + box.height / 2);
  await page.mouse.down();
  for (const part of [0.3, 0.5, 2 / 3]) await page.mouse.move(box.x + 10 + (box.width - 20) * part, box.y + box.height / 2);
  expect(await saved(page)).toEqual([]);
  await page.mouse.up();
  expect(await saved(page)).toEqual(['customColor']);
  expect(await savedValue(page, 'customColor')).toMatch(/^#[0-9a-f]{2}00ff$|^#00[0-9a-f]{2}ff$/);
});

test('pointing at a color shows it, leaving brings back the chosen one', async ({ page }) => {
  await open(page, { settings: { brightness: 'dark' } });
  await go(page);
  const chosen = await accent(page);
  await page.getByRole('radio', { name: 'Koralle' }).hover();
  expect(await accent(page)).toBe(tones('coral', '', true).accent);
  await page.getByRole('heading', { level: 1 }).hover();
  expect(await accent(page)).toBe(chosen);
  expect(await saved(page)).toEqual([]);
});

test('arrow keys choose within a row', async ({ page }) => {
  await open(page, { settings: { brightness: 'light' } });
  await go(page);
  await page.getByRole('radio', { name: 'Hell', exact: true }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('radio', { name: 'Dunkel', exact: true })).toBeFocused();
  await expect(page.getByRole('radio', { name: 'Dunkel', exact: true })).toBeChecked();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('radio', { name: 'Automatisch' })).toBeChecked();
  expect(await saved(page)).toEqual(['brightness', 'brightness']);
});

test('saved values hold on the next start', async ({ page }) => {
  await open(page, { settings: { color: 'teal', brightness: 'light', panes: { left: 260, right: 400 } } });
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  expect(await accent(page)).toBe(tones('teal', '', false).accent);
  expect((await page.getByRole('navigation').boundingBox())!.width).toBe(260);
  expect((await page.getByRole('complementary').boundingBox())!.width).toBe(400);
});

test('automatic follows Windows without a restart', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  await open(page);
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
});

test('how long backups stay', async ({ page }) => {
  await open(page);
  await go(page);
  const group = page.getByRole('radiogroup', { name: 'Sicherungen' });
  await expect(group.getByRole('radio', { checked: true })).toHaveText('30 Tage');
  await group.getByRole('radio', { name: '90 Tage' }).click();
  expect(await savedValue(page, 'keepBackups')).toBe(90);
  await group.getByRole('radio', { name: 'Immer' }).click();
  expect(await savedValue(page, 'keepBackups')).toBeNull();
  await expect(group.getByRole('radio', { checked: true })).toHaveText('Immer');
});
