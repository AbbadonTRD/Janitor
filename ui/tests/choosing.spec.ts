import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, savedValue, send } from './helpers';
import { sampleRun, sampleUpdate, sampleJunk } from './samples';
import { catalog, programs } from './states';

const DONE = { stage: 'done', done: 0, total: 0, milliseconds: 900 } as const;
const names = ['Alpha', 'Beta', 'Gamma', 'Delta'];
const updates = names.map((n) => sampleUpdate(n, n === 'Alpha' ? { program: 'hkcu:alpha' } : {}));
const right = (page: Page) => page.getByRole('complementary');
const row = (page: Page, name: string) => page.locator('.rows [data-id]', { hasText: name }).first();
const chosen = (page: Page) => page.locator('.rows input:checked');
const entry = (page: Page, name: string) => page.getByRole('menuitem', { name, exact: true });
const section = (page: Page, name: RegExp) => page.getByRole('navigation').getByRole('button', { name });
const press = (page: Page, name: string) => page.getByRole('main').getByRole('button', { name, exact: true }).click();
const toUpdates = async (page: Page, more = {}) => {
  await open(page, { programs, updates, settings: { language: 'en' }, ...more });
  await send(page, 'reading', DONE);
  await section(page, /Updates/).click();
};

test('updates: all, none, a range, and one with Ctrl and the right button', async ({ page }) => {
  await toUpdates(page);
  await press(page, 'Deselect all');
  await expect(chosen(page)).toHaveCount(0);
  expect(await savedValue(page, 'offUpdates')).toEqual(updates.map((u) => u.id));
  await press(page, 'Select all');
  await expect(chosen(page)).toHaveCount(4);
  await press(page, 'Deselect all');
  await row(page, 'Beta').click();
  await row(page, 'Delta').click({ modifiers: ['Shift'] });
  await expect(chosen(page)).toHaveCount(3);
  await row(page, 'Gamma').click({ button: 'right', modifiers: ['Control'] });
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(chosen(page)).toHaveCount(2);
  await expect(row(page, 'Gamma').getByRole('checkbox')).not.toBeChecked();
});

test('updates: the menu updates, removes and deselects', async ({ page }) => {
  await toUpdates(page);
  await row(page, 'Beta').click({ button: 'right' });
  await expect(page.getByRole('menuitem')).toHaveText(['Update 4 apps', 'Update to 5.2', 'Deselect']);
  await entry(page, 'Update to 5.2').click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Beta']]);
  await row(page, 'Alpha').click({ button: 'right' });
  await entry(page, 'Remove').click();
  await expect(right(page).getByRole('heading')).toHaveText('Alpha');
  await expect(row(page, 'Alpha').getByRole('checkbox')).toBeChecked();
  expect(await given(page, 'startRemove')).toEqual([]);
});

test('free up space: all, none and a range', async ({ page }) => {
  await open(page, { junk: [sampleJunk('temp'), sampleJunk('updaters'), sampleJunk('shaders'), sampleJunk('bin')], settings: { language: 'en' } });
  await section(page, /space/).click();
  await press(page, 'Select all');
  await expect(chosen(page)).toHaveCount(4);
  await press(page, 'Deselect all');
  await expect(chosen(page)).toHaveCount(0);
  await row(page, 'Temporary').click();
  await row(page, 'Shaders').click({ modifiers: ['Shift'] });
  await expect(chosen(page)).toHaveCount(3);
});

test('programs: a whole group at once, also without a search', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en' } });
  await section(page, /Games/).click();
  await press(page, 'Select all');
  await expect(chosen(page)).toHaveCount(1);
  await section(page, /All programs/).click();
  await row(page, 'Alpha').click({ button: 'right', modifiers: ['Control'] });
  await expect(chosen(page)).toHaveCount(2);
});

const shop = async (page: Page, more = {}) => {
  await open(page, { catalog, programs, settings: { language: 'en' }, ...more });
  await section(page, /Install apps/).click();
};

test('install: the menu installs right away', async ({ page }) => {
  await shop(page);
  await row(page, 'VLC').click({ button: 'right' });
  await expect(page.getByRole('menuitem')).toHaveText(['Install', 'Select']);
  await answerWith(page, { run: sampleRun({ kind: 'install' }) });
  await entry(page, 'Install').click();
  expect(await given(page, 'startInstall')).toEqual([['VideoLAN.VLC']]);
  await expect(right(page).getByRole('progressbar')).toBeVisible();
});

test('install: a range and a whole group', async ({ page }) => {
  await shop(page);
  await page.getByRole('button', { name: 'Browsers' }).click();
  const tiles = page.locator('.tiles button.tile');
  await tiles.nth(0).click();
  await tiles.nth(2).click({ modifiers: ['Shift'] });
  await expect(right(page).getByRole('heading').first()).toHaveText('3 apps selected');
  await press(page, 'Select all');
  await expect(page.locator('.tiles button.tile.chosen')).toHaveCount(await tiles.count());
});

test('install: what is there can be found and removed', async ({ page }) => {
  await shop(page, { programs: [...programs, { ...programs[0]!, id: 'hkcu:steam', name: 'Steam' }] });
  await row(page, 'Steam').click({ button: 'right' });
  await entry(page, 'Remove').click();
  await expect(right(page).getByRole('heading')).toHaveText('Steam');
});

test('install: what was removed does not count as installed any more, also in a search', async ({ page }) => {
  const own = { id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: null, version: '3', installed: '3', scope: 'unknown' as const, asksOnce: false, extra: null, program: null };
  await shop(page, { found: [own] });
  await page.keyboard.type('fire');
  await expect(row(page, 'Fire Tool')).toContainText('Installed');
  await answerWith(page, { found: [{ ...own, installed: null }], catalog: catalog.map((a) => ({ ...a, installed: null })) });
  await send(page, 'change', { added: [], changed: [], removed: ['hkcu:alpha'] });
  await expect(row(page, 'Fire Tool')).not.toContainText('Installed');
});

test('a collection says what is there already and what is missing', async ({ page }) => {
  await shop(page);
  const set = page.getByRole('checkbox', { name: /^Gaming/ });
  await expect(set.locator('.names')).toHaveText('Epic Games Launcher, GOG Galaxy, Discord, OBS Studio');
  await expect(set).toContainText('Already here: Steam');
  await set.click();
  await expect(right(page)).toContainText('Already here: Steam');
});

test('neighbouring collections are equally tall, and the fullest one leaves the same room above and below', async ({ page }) => {
  await shop(page);
  const rows = await page.locator('.sets button').evaluateAll((all) =>
    Object.values(Object.groupBy(all.map((e) => {
      const [own, first, last] = [e, e.firstElementChild!, e.lastElementChild!].map((x) => x.getBoundingClientRect());
      return { top: Math.round(own!.top), height: own!.height, above: first!.top - own!.top, below: own!.bottom - last!.bottom };
    }), (e) => e.top)),
  );
  for (const row of rows) {
    expect(new Set(row!.map((e) => e.height)).size).toBe(1);
    const fullest = row!.reduce((x, y) => (y.below < x.below ? y : x));
    expect(Math.abs(fullest.above - fullest.below)).toBeLessThanOrEqual(1);
  }
});

test('the menu never marks two entries', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en' } });
  await row(page, 'Alpha').click({ button: 'right' });
  const lit = () =>
    page.getByRole('menuitem').evaluateAll((all) => all.filter((e) => getComputedStyle(e).backgroundColor !== 'rgba(0, 0, 0, 0)').map((e) => e.textContent!.trim()));
  // Opened with the mouse, nothing is chosen beforehand.
  expect(await lit()).toEqual([]);
  await entry(page, 'Select').hover();
  expect(await lit()).toEqual(['Select']);
  await page.keyboard.press('ArrowUp');
  expect(await lit()).toEqual(['Open folder']);
  await entry(page, 'Remove').hover();
  expect(await lit()).toEqual(['Remove']);
  await page.mouse.move(1200, 700);
  expect(await lit()).toEqual([]);
});

test('all columns stand the same way, and a switch turns them', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en' } });
  /** How much of the free room lies left of the text, from 0 to 1. */
  const stand = (line: string) =>
    page.locator(line).first().locator('> :not(:first-child)').evaluateAll((all) =>
      all.map((e) => {
        const [cell, text] = [e.getBoundingClientRect(), e.firstElementChild!.getBoundingClientRect()];
        return Math.round(((text.left - cell.left) / (cell.width - text.width)) * 100) / 100;
      }),
    );
  for (const [name, align, at] of [['', 'left', 0], ['Centered', 'center', 0.5], ['Right', 'right', 1], ['Left', 'left', 0]] as const) {
    if (name) {
      await page.getByRole('radio', { name }).click();
      expect(await savedValue(page, 'align')).toBe(align);
    }
    for (const line of ['.rows .line', '.titles']) await expect.poll(() => stand(line)).toEqual(Array(4).fill(at));
  }
});

test('what is selected and touched takes the highlight color', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en', brightness: 'light', color: 'custom', customColor: '#ff8cc8' } });
  await row(page, 'Alpha').click();
  const [r, g, b] = await row(page, 'Alpha').evaluate((e) => {
    const paint = document.createElement('canvas').getContext('2d')!;
    paint.fillStyle = '#c9d0d5';
    paint.fillRect(0, 0, 1, 1);
    paint.fillStyle = getComputedStyle(e).backgroundColor;
    paint.fillRect(0, 0, 1, 1);
    return [...paint.getImageData(0, 0, 1, 1).data];
  });
  // Clearly pink, not grey with a hint of it.
  expect(r! - g!).toBeGreaterThan(40);
  expect(b! - g!).toBeGreaterThan(15);
});

test('a collection names only the app that is missing', async ({ page }) => {
  const all = catalog.map((c) => ({ ...c, installed: c.id === 'VideoLAN.VLC' ? null : '1' }));
  await open(page, { catalog: all, settings: { language: 'en' } });
  await section(page, /Install apps/).click();
  await expect(page.locator('.sets .names').first()).toHaveText('VLC');
  await expect(page.locator('.sets button').nth(1)).toContainText('You have all of it');
});
