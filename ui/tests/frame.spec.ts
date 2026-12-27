import { expect, test } from '@playwright/test';
import { calls, open } from './helpers';

test('listens and colors the page before the window shows', async ({ page }) => {
  await open(page, { settings: { brightness: 'light', language: 'fr' } });
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
  expect((await calls(page)).slice(0, 3)).toEqual(['listen', 'start', 'run']);
});

test('title bar and sections', async ({ page }) => {
  await open(page);
  await expect(page.getByRole('banner')).toHaveText('Janitor');
  await expect(page.getByRole('banner')).toHaveAttribute('data-tauri-drag-region', '');
  await page.getByRole('button', { name: 'Maximieren' }).click();
  await page.getByRole('button', { name: 'Verkleinern' }).click();
  await page.getByRole('button', { name: 'Minimieren' }).click();
  await page.getByRole('button', { name: 'Schliessen' }).click();
  expect((await calls(page)).slice(-4)).toEqual(['maximize', 'maximize', 'minimize', 'close']);
  await expect(page.getByRole('navigation').getByRole('button')).toHaveText([/Alle Programme/, /Spiele/, /Anwendungen/, /Treiber und Geräte/, /Laufzeiten/, /Updates/, /Apps installieren/, /Paketmanager/, /Platz schaffen/, /Treiber prüfen/, /Verlauf/, /Problem melden/, /Einstellungen/]);
});

test('the sections: the groups, a line, the settings', async ({ page }) => {
  await open(page);
  const nav = page.getByRole('navigation');
  await expect(nav.getByRole('heading')).toHaveCount(0);
  // Exactly one thing is lit at any time.
  await expect(nav.locator('[aria-pressed="true"]')).toHaveText([/Alle/]);
  await nav.getByRole('button', { name: 'Einstellungen' }).click();
  await expect(nav.locator('[aria-pressed="true"]')).toHaveText([/Einstellungen/]);
  // A group leads straight back to the list.
  await nav.getByRole('button', { name: /Spiele/ }).click();
  await expect(page.getByRole('searchbox')).toBeVisible();
  await expect(nav.locator('[aria-pressed="true"]')).toHaveText([/Spiele/]);
});

test('nothing in the settings looks like a button without being one', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Einstellungen' }).click();
  await expect(page.locator('[inert]')).toHaveCount(0);
  await expect(page.locator('#right')).toHaveCount(0);
  await expect(page.getByRole('separator', { name: 'Breite der Spalte rechts' })).toHaveCount(0);
  const [middle, width] = [(await page.getByRole('main').boundingBox())!, page.viewportSize()!.width];
  expect(Math.round(middle.x + middle.width)).toBe(width);
});

test('nothing of the browser shows through', async ({ page }) => {
  await open(page);
  await page.evaluate(() => void ((window as unknown as { stays: boolean }).stays = true));
  const prevented = await page.evaluate(() => {
    const events = [
      new MouseEvent('contextmenu', { bubbles: true, cancelable: true }),
      ...[
        { key: 'F5' },
        { key: 'F3' },
        { key: 'F7' },
        { key: 'r', ctrlKey: true },
        { key: 'R', ctrlKey: true, shiftKey: true },
        { key: 'p', ctrlKey: true },
        { key: 'g', ctrlKey: true },
        { key: '+', ctrlKey: true },
        { key: '-', ctrlKey: true },
        { key: '0', ctrlKey: true },
        { key: 'ArrowLeft', altKey: true },
      ].map((init) => new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })),
      new WheelEvent('wheel', { bubbles: true, cancelable: true, ctrlKey: true }),
    ];
    return events.map((event) => !document.body.dispatchEvent(event));
  });
  expect(prevented).toEqual(prevented.map(() => true));
  await page.keyboard.press('F5');
  expect(await page.evaluate(() => (window as unknown as { stays?: boolean }).stays)).toBe(true);
});

test('copy and paste still work', async ({ page }) => {
  await open(page);
  const free = await page.evaluate(() =>
    ['c', 'v', 'x', 'a', 'z'].map((key) => document.body.dispatchEvent(new KeyboardEvent('keydown', { key, ctrlKey: true, bubbles: true, cancelable: true }))),
  );
  expect(free).toEqual([true, true, true, true, true]);
});

test('the search of the browser stays away where there is no list', async ({ page }) => {
  await open(page);
  await page.getByRole('button', { name: 'Einstellungen' }).click();
  const free = await page.evaluate(() => document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'f', ctrlKey: true, bubbles: true, cancelable: true })));
  expect(free).toBe(false);
});

test('a failed start says so and can be closed', async ({ page }) => {
  await open(page, { programs: null as never }, 'page');
  await expect(page.getByRole('alert')).toHaveText('Janitor could not start. Close this window and open Janitor again.');
  await expect(page.locator('html')).toHaveAttribute('data-theme', /dark|light/);
  await page.getByRole('button', { name: 'Close' }).click();
  expect((await calls(page)).at(-1)).toBe('close');
  expect(await calls(page)).not.toContain('refresh');
});
