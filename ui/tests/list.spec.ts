import { expect, test, type Page } from '@playwright/test';
import { calls, open, saved, savedValue, send } from './helpers';
import { sample } from './samples';

const number = (i: number) => String(i).padStart(3, '0');
/** Probe 001 to Probe 100, the first one is the largest. */
const hundred = Array.from({ length: 100 }, (_, i) =>
  sample(`hklm64:p${number(i + 1)}`, { name: `Probe ${number(i + 1)}`, sizeKb: (200 - i) * 1024 }),
);
const row = (page: Page, name: string) => page.locator('.rows .line', { hasText: name });
const first = (page: Page) => page.locator('.rows .line').first();
const box = (page: Page, name: string) => row(page, name).getByRole('checkbox');
const update = {
  added: [sample('hklm64:huge', { name: 'Huge', sizeKb: 90_000_000 })],
  changed: [{ ...hundred[39]!, version: '2.0' }],
  removed: ['hklm64:p003'],
};

test('fresh data moves nothing', async ({ page }) => {
  await open(page, { programs: hundred });
  await row(page, 'Probe 040').click();
  await page.locator('.rows').evaluate((rows) => (rows.scrollTop = 41 * 50));
  const before = await row(page, 'Probe 060').boundingBox();
  await send(page, 'change', update);
  await expect(page.getByRole('navigation')).toContainText('Alle Programme 100');
  await expect(box(page, 'Probe 040')).toBeChecked();
  await expect(row(page, 'Probe 040')).toContainText('2.0');
  const after = await row(page, 'Probe 060').boundingBox();
  expect(Math.abs(after!.y - before!.y)).toBeLessThanOrEqual(1);
});

test('a new width keeps the place in the list, a new order starts at the top', async ({ page }) => {
  await open(page, { programs: hundred });
  const rows = page.locator('.rows');
  await rows.evaluate((r) => (r.scrollTop = 41 * 50));
  await page.getByRole('separator', { name: 'Breite von Version' }).press('ArrowLeft');
  await page.getByRole('separator', { name: 'Breite der Bereiche links' }).press('ArrowRight');
  expect(await saved(page)).toEqual(['columns', 'panes']);
  expect(await rows.evaluate((r) => r.scrollTop)).toBe(41 * 50);
  await page.getByRole('button', { name: 'Name', exact: true }).click();
  await expect.poll(() => rows.evaluate((r) => r.scrollTop)).toBe(0);
});

test('nothing slips away under the pointer at the top either', async ({ page }) => {
  await open(page, { programs: hundred });
  await row(page, 'Probe 005').hover();
  const before = await row(page, 'Probe 005').boundingBox();
  await send(page, 'change', { added: update.added, changed: [], removed: [] });
  await expect(row(page, 'Huge')).toBeAttached();
  expect(Math.abs((await row(page, 'Probe 005').boundingBox())!.y - before!.y)).toBeLessThanOrEqual(1);
});

test('focus survives fresh data, also when its row moves or goes', async ({ page }) => {
  await open(page, { programs: hundred });
  const focused = () => page.evaluate(() => document.activeElement?.closest('.line')?.textContent ?? '');
  await box(page, 'Probe 040').focus();
  await send(page, 'change', update);
  await expect.poll(focused).toContain('Probe 040');
  await send(page, 'change', { added: [], changed: [{ ...hundred[39]!, sizeKb: 1 }], removed: [] });
  await expect(page.locator('.rows .line').last()).toContainText('Probe 040');
  await expect.poll(focused).toContain('Probe 040');
  await box(page, 'Probe 050').focus();
  await send(page, 'change', { added: [], changed: [], removed: ['hklm64:p050'] });
  await expect.poll(focused).toContain('Probe 051');
});

test('keyboard only', async ({ page }) => {
  await open(page, { programs: hundred });
  const search = page.getByRole('searchbox');
  await page.keyboard.type('pro');
  await expect(search).toBeFocused();
  await expect(search).toHaveValue('pro');
  await page.keyboard.press('ArrowDown');
  await expect(box(page, 'Probe 001')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Space');
  await expect(box(page, 'Probe 002')).toBeChecked();
  await page.keyboard.press('PageDown');
  await expect(box(page, 'Probe 012')).toBeFocused();
  await page.keyboard.press('End');
  await expect(box(page, 'Probe 100')).toBeFocused();
  await expect(box(page, 'Probe 100')).toBeInViewport();
  await page.keyboard.press('Home');
  await expect(box(page, 'Probe 001')).toBeFocused();
  await expect(box(page, 'Probe 001')).toBeInViewport();
  await page.keyboard.press('ArrowUp');
  await expect(search).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(search).toHaveValue('');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Control+f');
  await expect(search).toBeFocused();
  // Only one stop for Tab in the whole list.
  expect(await page.locator('.rows input[tabindex="0"]').count()).toBe(1);
});

test('shift selects a range', async ({ page }) => {
  await open(page, { programs: hundred });
  await row(page, 'Probe 002').click();
  await row(page, 'Probe 005').click({ modifiers: ['Shift'], position: { x: 300, y: 20 } });
  await expect(page.locator('.rows input:checked')).toHaveCount(4);
  // The next range starts at the row clicked last. Its end was selected, so both come out again.
  await row(page, 'Probe 004').click({ modifiers: ['Shift'] });
  await expect(page.locator('.rows input:checked')).toHaveCount(2);
});

test('a program on a missing drive cannot be selected and says why', async ({ page }) => {
  await open(page, { programs: [sample('hkcu:gone', { name: 'Gone', location: 'E:\\Gone', removal: 'driveMissing' })] });
  await row(page, 'Gone').click({ force: true });
  await expect(box(page, 'Gone')).not.toBeChecked();
  await row(page, 'Gone').getByText('Laufwerk fehlt').hover();
  await expect(page.getByRole('tooltip')).toHaveText('Schliess das Laufwerk E: an, dann kannst du das Programm auswählen.');
});

test('sorting is saved and holds on the next start', async ({ page }) => {
  await open(page, { programs: hundred });
  await page.getByRole('main').getByRole('button', { name: 'Name' }).click();
  expect(await saved(page)).toEqual(['sort']);
  expect(await savedValue(page, 'sort')).toEqual({ field: 'name', ascending: true });
  await expect(first(page)).toContainText('Probe 001');
  await page.getByRole('main').getByRole('button', { name: 'Name' }).click();
  await expect(first(page)).toContainText('Probe 100');
  await open(page, { programs: hundred, settings: { sort: { field: 'name', ascending: false } } });
  await expect(first(page)).toContainText('Probe 100');
});

test('an empty search names what was searched', async ({ page }) => {
  await open(page, { programs: [...hundred, sample('hkcu:g', { name: 'Game', group: 'games' })] });
  await page.getByRole('searchbox').fill('xyz');
  await expect(page.getByRole('main')).toContainText('Nichts gefunden für «xyz».');
  await page.getByRole('main').getByRole('button', { name: 'Suche leeren' }).last().click();
  await expect(page.locator('.rows .line')).toHaveCount(101);
  await page.getByRole('button', { name: /Spiele/ }).click();
  await page.getByRole('searchbox').fill('Probe 01');
  await expect(page.getByRole('main')).toContainText('Unter «Spiele» gibt es nichts zu «Probe 01», in allen Programmen schon.');
  await page.getByRole('button', { name: '10 Treffer in allen zeigen' }).click();
  await expect(page.locator('.rows .line')).toHaveCount(10);
  await page.getByRole('button', { name: 'Alle auswählen' }).click();
  await expect(page.locator('.rows input:checked')).toHaveCount(10);
  await page.getByRole('button', { name: 'Alle abwählen' }).click();
  await expect(page.locator('.rows input:checked')).toHaveCount(0);
});

test('notes', async ({ page }) => {
  for (const [origin, word] of [['replaced', 'beschädigt'], ['newerVersion', 'neueren Version'], ['locked', 'sperrt']] as const) {
    await open(page, { origin });
    await expect(page.getByRole('status')).toContainText(word);
  }
  await open(page);
  await expect(page.getByRole('status')).toHaveText('');
  await send(page, 'unreadable', ['hklm64']);
  await expect(page.getByRole('status')).toContainText('vielleicht nicht vollständig');
});

test('names from the registry are only text', async ({ page }) => {
  const evil = '<img src=x onerror="window.__EVIL__=1"><b>bold</b>';
  await open(page, { programs: [sample('hkcu:evil', { name: evil, version: '<i>1</i>' })] });
  await expect(first(page)).toContainText(evil);
  await page.getByRole('searchbox').fill('<b>nothing</b>');
  await expect(page.getByRole('main')).toContainText('Nichts gefunden für «<b>nothing</b>».');
  expect(await page.evaluate(() => (window as unknown as Record<string, unknown>).__EVIL__)).toBeUndefined();
});

test('pictures arrive later, a plate keeps them visible', async ({ page }) => {
  await open(page, { programs: [sample('hkcu:a', { name: 'Alpha' })] });
  await expect(first(page).locator('.icon')).toHaveText('A');
  await send(page, 'icons', [{ id: 'hkcu:a', plate: 'white' }]);
  await expect(first(page).locator('img.icon')).toHaveClass(/white/);
  const before = await first(page).locator('img').getAttribute('src');
  await send(page, 'icons', [{ id: 'hkcu:a', plate: 'none' }]);
  await expect(first(page).locator('img')).not.toHaveAttribute('src', before!);
});

test('the list is on screen before the refresh begins', async ({ page }) => {
  await open(page, { programs: hundred });
  await expect.poll(() => calls(page)).toEqual(['listen', 'start', 'run', 'mark page', 'mark list', 'refresh', 'watchMemory']);
});

test('1000 programs: a key in the search takes less than 50 ms', async ({ page }) => {
  const thousand = Array.from({ length: 1000 }, (_, i) => sample(`hklm64:t${i}`, { name: `Tool ${i} ${i % 7 ? 'alpha' : 'beta'}`, sizeKb: i * 900 }));
  await open(page, { programs: thousand });
  const times = await page.evaluate(async () => {
    const input = document.querySelector<HTMLInputElement>('input[type="search"]')!;
    const frame = () => new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    const out: number[] = [];
    for (const text of ['b', 'be', 'bet', 'beta', 'bet', 'be', 'b', '', 'a', '']) {
      await frame();
      const start = performance.now();
      input.value = text;
      input.dispatchEvent(new Event('input', { bubbles: true }));
      await Promise.resolve();
      document.body.offsetHeight;
      out.push(performance.now() - start);
    }
    return out;
  });
  console.log('ms per key:', times.map((t) => t.toFixed(1)).join(' '));
  expect(times.sort((a, b) => a - b)[Math.floor(times.length / 2)]).toBeLessThan(50);
});
