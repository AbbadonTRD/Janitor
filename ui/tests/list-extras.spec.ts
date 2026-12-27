import { expect, test, type Page } from '@playwright/test';
import { given, open, send } from './helpers';
import { sample } from './samples';

const programs = [
  sample('hkcu:web', { name: 'Webber', kind: 'store' }),
  sample('hkcu:chat', { name: 'Chatter', group: 'games' }),
  sample('hkcu:rest', { name: 'Leftover', removal: 'entryOnly' }),
];
const right = (page: Page) => page.getByRole('complementary');
const chip = (page: Page, name: string) => page.getByRole('group', { name: 'Schnellfilter' }).getByRole('button', { name });
const names = (page: Page) => page.locator('.rows .line b');

test('a long reading is shown on the right, the list stays usable', async ({ page }) => {
  await open(page, { programs });
  await send(page, 'reading', { stage: 'sizes', done: 12, total: 40, milliseconds: 500 });
  await expect(right(page)).toContainText('Ordner werden gemessen');
  await expect(right(page)).toContainText('12 von 40');
  await expect(page.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '12');
  await names(page).first().click();
  await expect(right(page).getByRole('heading')).toHaveText('Chatter');
  await names(page).first().click();
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 900 });
  await expect(page.getByRole('progressbar')).toHaveCount(0);
  await expect(right(page)).toContainText(/3 Programme, aktuell seit \d\d:\d\d/);
});

test('memory of running programs, only while the list is there', async ({ page }) => {
  await open(page, { programs });
  const row = page.locator('.rows .line', { hasText: 'Webber' });
  const before = await row.boundingBox();
  await send(page, 'memory', { 'hkcu:web': 412 * 1024 });
  await expect(row).toContainText('412 MB RAM');
  expect(await row.boundingBox()).toEqual(before);
  await expect(page.locator('.ram')).toHaveCount(1);
  expect(await given(page, 'watchMemory')).toEqual([true]);
  await page.getByRole('button', { name: 'Einstellungen' }).click();
  await expect.poll(() => given(page, 'watchMemory')).toEqual([true, false]);
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.getByRole('button', { name: /Alle Programme/ }).click();
  expect(await given(page, 'watchMemory')).toEqual([true, false]);
});

test('every filter is there in full, however many there are', async ({ page }) => {
  await open(page, { programs });
  await send(page, 'memory', { 'hkcu:web': 2048, 'hkcu:chat': 1024 });
  await send(page, 'traits', { autostart: ['hkcu:chat'], browsers: ['hkcu:web'] });
  await expect(page.locator('.filters button')).toHaveCount(5);
  for (const width of [1240, 720])
    for (const language of ['de', 'en', 'fr', 'it'] as const) {
      await page.setViewportSize({ width, height: 700 });
      await page.evaluate((l) => window.__SPEAK__(l), language);
      const cut = () => page.evaluate(() => {
        const box = document.querySelector('.filters')!.getBoundingClientRect();
        const end = Math.min(box.right, document.querySelector('.switch')!.getBoundingClientRect().left);
        const below = document.querySelector('.titles')!.getBoundingClientRect().top;
        return [...document.querySelectorAll('.filters button')].filter((b) => {
          const { left, right, top, bottom } = b.getBoundingClientRect();
          return left < box.left || right > end || top < box.top || bottom > below;
        }).map((b) => b.textContent);
      });
      // Asked until it is so. Right after a window has changed its size, a busy PC may not have placed everything yet.
      await expect.poll(cut, `${language} ${width}`).toEqual([]);
      // A second line of filters takes the titles and the rows down with it.
      await expect
        .poll(() => page.evaluate(() => document.querySelector('.rows .line')!.getBoundingClientRect().top - document.querySelector('.titles')!.getBoundingClientRect().bottom), `${language} ${width}`)
        .toBeGreaterThanOrEqual(0);
    }
});

test('filters act together with the group and the search', async ({ page }) => {
  await open(page, { programs });
  // Nothing runs yet, so there is nothing to filter for.
  await expect(page.locator('.filters button')).toHaveText([/Store Apps 1/, /Nur noch ein Eintrag 1/]);
  await send(page, 'memory', { 'hkcu:web': 2048, 'hkcu:chat': 1024 });
  await send(page, 'traits', { autostart: ['hkcu:chat'], browsers: ['hkcu:web'] });
  await chip(page, 'Läuft gerade').click();
  await expect(names(page)).toHaveText(['Chatter', 'Webber'], { useInnerText: true });
  await chip(page, 'Startet mit Windows').click();
  await expect(names(page)).toHaveText(['Chatter']);
  await page.getByRole('navigation').getByRole('button', { name: /Anwendungen/ }).click();
  await expect(names(page)).toHaveCount(0);
  await expect(chip(page, 'Startet mit Windows')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.empty')).toContainText('Mit diesen Filtern bleibt nichts übrig.');
  await page.getByRole('button', { name: 'Filter aufheben' }).click();
  await expect(names(page)).toHaveText(['Leftover', 'Webber']);
  await expect(page.getByRole('searchbox')).toBeFocused();
});
