import { expect, test, type Locator, type Page } from '@playwright/test';
import { open, saved, savedValue } from './helpers';
import { sample } from './samples';

const programs = [
  sample('hkcu:a', { name: 'Alpha', sizeKb: 1024 * 1024 }),
  sample('hkcu:b', { name: 'Beta', sizeKb: 512 * 1024 }),
  sample('hkcu:r', { name: 'Runtime', sizeKb: null, group: 'runtimes' }),
];
const width = async (l: Locator) => Math.round((await l.boundingBox())!.width);
const drag = async (page: Page, what: Locator, dx: number) => {
  const box = (await what.boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx / 2, y);
  await page.mouse.move(x + dx, y);
  await page.mouse.up();
};
const cells = (page: Page) => page.locator('.titles > span');

test('areas: drag, double click and arrow keys', async ({ page }) => {
  await open(page, { programs });
  const [left, right] = [page.getByRole('navigation'), page.getByRole('complementary')];
  const line = page.getByRole('separator', { name: 'Breite der Bereiche links' });
  await drag(page, line, 60);
  expect(await width(left)).toBe(256);
  expect(await saved(page)).toEqual(['panes']);
  expect(await savedValue(page, 'panes')).toEqual({ left: 256, right: 320 });
  await line.dblclick();
  expect(await width(left)).toBe(196);
  await line.press('ArrowRight');
  expect(await width(left)).toBe(212);
  const other = page.getByRole('separator', { name: 'Breite der Spalte rechts' });
  await drag(page, other, -40);
  expect(await width(right)).toBe(360);
  await other.press('ArrowLeft');
  expect(await width(right)).toBe(376);
  await other.press('Enter');
  expect(await width(right)).toBe(320);
  await expect(other).toHaveAttribute('aria-valuenow', '320');
});

test('a click on a line changes and saves nothing', async ({ page }) => {
  await open(page, { programs });
  await page.getByRole('separator', { name: 'Breite der Bereiche links' }).click();
  expect(await saved(page)).toEqual([]);
});

test('columns: dragging is saved and holds on the next start', async ({ page }) => {
  await open(page, { programs });
  const grip = page.getByRole('separator', { name: 'Breite von Version' });
  const [version, size] = [await width(cells(page).nth(1)), await width(cells(page).nth(2))];
  await drag(page, grip, -30);
  expect(await width(cells(page).nth(1))).toBe(version - 30);
  expect(await width(cells(page).nth(2))).toBe(size + 30);
  expect(await saved(page)).toEqual(['columns']);
  // Head and rows stay in line.
  for (const i of [1, 2, 3, 4]) {
    const [head, cell] = [await cells(page).nth(i).boundingBox(), await page.locator('.rows .line').first().locator('> *').nth(i).boundingBox()];
    expect(Math.abs(head!.x - cell!.x)).toBeLessThanOrEqual(1);
  }
  await page.setViewportSize({ width: 1500, height: 780 });
  await open(page, { programs, settings: { columns: [120, 90, 90, 150] } });
  for (const [i, w] of [120, 90, 90, 150].entries()) expect(await width(cells(page).nth(i + 1))).toBe(w);
});

test('columns: double click fits the content, arrow keys move the line', async ({ page }) => {
  await page.setViewportSize({ width: 1500, height: 780 });
  await open(page, { programs: [sample('hkcu:long', { name: 'Long', version: '2026.12.22.1234567890' })] });
  const version = cells(page).nth(1);
  const text = page.locator('.rows .line').first().locator('> *').nth(1).locator('.clip');
  expect(await text.evaluate((e) => e.scrollWidth > e.clientWidth)).toBe(true);
  await page.getByRole('separator', { name: 'Breite von Version' }).dblclick();
  expect(await text.evaluate((e) => e.scrollWidth > e.clientWidth)).toBe(false);
  const before = await width(version);
  await page.getByRole('separator', { name: 'Breite von Version' }).press('ArrowLeft');
  expect(await width(version)).toBe(before - 8);
});

test('right column', async ({ page }) => {
  await open(page, { programs });
  const right = page.getByRole('complementary');
  await expect(right.getByRole('heading')).toHaveText('Nichts ausgewählt');
  await page.locator('.rows .line', { hasText: 'Alpha' }).click();
  await page.locator('.rows .line', { hasText: 'Beta' }).click();
  await expect(right.getByRole('heading')).toHaveText('2 Programme ausgewählt');
  await expect(right).toContainText('Zusammen 1.5 GB.');
  await right.getByRole('button', { name: 'Auswahl leeren' }).click();
  await expect(right).toContainText('2 Programme abgewählt.');
  await right.getByRole('button', { name: 'Rückgängig' }).click();
  await expect(page.locator('.rows input:checked')).toHaveCount(2);
  await page.locator('.rows .line', { hasText: 'Runtime' }).click();
  await expect(right).toContainText('Zusammen mindestens 1.5 GB.');
  await expect(right).toContainText('1 davon ist eine Laufzeit.');
  await right.getByRole('button', { name: 'Laufzeiten behalten' }).click();
  await expect(right.getByRole('heading')).toHaveText('2 Programme ausgewählt');
  await expect(right.getByRole('button', { name: 'Laufzeiten behalten' })).toHaveCount(0);
  await right.getByRole('button', { name: 'Beta abwählen' }).click();
  await expect(right.getByRole('heading')).toHaveText('Alpha');
  await expect(right.getByRole('button', { name: '1 Programm entfernen' })).toBeEnabled();
});

test('a selected program can be found again in the list', async ({ page }) => {
  const many = Array.from({ length: 80 }, (_, i) => sample(`hkcu:${i}`, { name: `Tool ${i}`, sizeKb: 90_000 - i * 1000 }));
  await open(page, { programs: many });
  await page.locator('.rows .line', { hasText: 'Tool 2' }).first().click();
  await page.getByRole('searchbox').fill('Tool 7');
  await page.getByRole('complementary').getByRole('button', { name: 'Tool 2', exact: true }).click();
  await expect(page.getByRole('searchbox')).toHaveValue('');
  await expect(page.locator('.rows .line.flash')).toContainText('Tool 2');
  await expect(page.locator('.rows .line.flash')).toBeInViewport();
});

test('narrow window, 720 by 600', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await open(page, { programs });
  await page.locator('.rows .line', { hasText: 'Alpha' }).click();
  const [panel, list] = [(await page.getByRole('complementary').boundingBox())!, (await page.locator('.rows').boundingBox())!];
  expect(panel.y).toBeGreaterThan(list.y);
  expect(panel.y + panel.height).toBeLessThanOrEqual(600);
  expect(panel.x).toBeGreaterThan(0);
  expect(await page.getByRole('complementary').evaluate((e) => getComputedStyle(e).backdropFilter)).not.toBe('none');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(720);
  await expect(page.getByRole('separator', { name: 'Breite der Bereiche links' })).toBeHidden();
  // The last row can be scrolled out from under the panel.
  await page.locator('.rows').evaluate((e) => (e.scrollTop = e.scrollHeight));
  const last = (await page.locator('.rows .line').last().boundingBox())!;
  expect(last.y + last.height).toBeLessThanOrEqual(panel.y);
});
