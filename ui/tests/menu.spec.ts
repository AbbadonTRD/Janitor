import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, send } from './helpers';
import { sampleRun, sampleUpdate } from './samples';
import { pick, programs } from './states';

const row = (page: Page, name: string) => page.locator('.rows .line', { hasText: name }).first();
const box = (page: Page, name: string) => row(page, name).getByRole('checkbox');
const menu = (page: Page) => page.getByRole('menu');
const entry = (page: Page, name: string) => page.getByRole('menuitem', { name });

test('remove from the menu selects and shows the preview, nothing more', async ({ page }) => {
  await open(page, { programs });
  await pick(page, 'Runtime');
  await row(page, 'Alpha').click({ button: 'right' });
  await expect(page.getByRole('menuitem')).toHaveText(['Entfernen', 'Nach Updates suchen', 'Ordner öffnen', 'Auswählen']);
  await entry(page, 'Entfernen').click();
  await expect(menu(page)).toHaveCount(0);
  await expect(page.locator('.rows input:checked')).toHaveCount(1);
  await expect(box(page, 'Alpha')).toBeChecked();
  const main = page.getByRole('complementary').getByRole('button', { name: '1 Programm entfernen' });
  await expect(main).toBeFocused();
  await expect(main).toBeEnabled();
  expect(await given(page, 'startRemove')).toEqual([]);
});

test('within the selection it means the whole selection', async ({ page }) => {
  await open(page, { programs });
  await pick(page, 'Alpha', 'Notes');
  await row(page, 'Notes').click({ button: 'right' });
  // No folder is known for this one.
  await expect(page.getByRole('menuitem')).toHaveText(['2 Programme entfernen', 'Nach Updates suchen', 'Abwählen']);
  await entry(page, '2 Programme entfernen').click();
  await expect(page.locator('.rows input:checked')).toHaveCount(2);
  await row(page, 'Notes').click({ button: 'right' });
  await entry(page, 'Abwählen').click();
  await expect(box(page, 'Notes')).not.toBeChecked();
});

for (const keys of ['Shift+F10', 'ContextMenu'])
  test(`keyboard only: ${keys}`, async ({ page }) => {
    await open(page, { programs });
    await box(page, 'Alpha').focus();
    await page.keyboard.press(keys);
    await expect(entry(page, 'Entfernen')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(entry(page, 'Nach Updates suchen')).toBeFocused();
    await page.keyboard.press('End');
    await expect(entry(page, 'Auswählen')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(entry(page, 'Entfernen')).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await page.keyboard.press('Home');
    await expect(entry(page, 'Entfernen')).toBeFocused();
    // Letters do not reach the search.
    await page.keyboard.press('a');
    await expect(page.getByRole('searchbox')).toHaveValue('');
    await page.keyboard.press('Escape');
    await expect(menu(page)).toHaveCount(0);
    await expect(box(page, 'Alpha')).toBeFocused();
    await page.keyboard.press(keys);
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect.poll(() => given(page, 'openFolder')).toEqual(['hkcu:alpha']);
    await expect(box(page, 'Alpha')).toBeFocused();
  });

test('closes on click outside, scroll, resize and blur', async ({ page }) => {
  await open(page, { programs });
  const ways: (() => Promise<unknown>)[] = [
    () => page.mouse.click(1200, 700),
    () => page.locator('.rows').evaluate((e) => e.scrollBy(0, 5)),
    () => page.setViewportSize({ width: 1200, height: 780 }),
    () => page.evaluate(() => window.dispatchEvent(new Event('blur'))),
  ];
  for (const way of ways) {
    await row(page, 'Alpha').click({ button: 'right' });
    await expect(menu(page)).toBeVisible();
    await page.waitForTimeout(100);
    await way();
    await expect(menu(page)).toHaveCount(0);
  }
});

test('stays inside the window, and only rows have one', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await open(page, { programs });
  await page.mouse.click(705, 400, { button: 'right' });
  const { x, y, width, height } = (await menu(page).boundingBox())!;
  expect(x + width).toBeLessThanOrEqual(720);
  expect(y + height).toBeLessThanOrEqual(600);
  await page.keyboard.press('Escape');
  for (const place of ['nav', 'banner', '.head', '#right']) {
    const at = place === 'banner' ? page.getByRole('banner') : page.locator(place === 'nav' ? '#sections' : place);
    await at.click({ button: 'right', position: { x: 5, y: 5 } });
    await expect(menu(page)).toHaveCount(0);
  }
});

test('a missing drive and a run say why it cannot be removed', async ({ page }) => {
  await open(page, { programs });
  await row(page, 'Drive').click({ button: 'right', force: true });
  await expect(page.getByRole('menuitem')).toHaveText([/Entfernen\s+Laufwerk fehlt/]);
  await expect(entry(page, 'Entfernen')).toBeDisabled();
  await page.keyboard.press('Enter');
  await expect(menu(page)).toBeVisible();
  await open(page, { programs, run: sampleRun() });
  await row(page, 'Alpha').click({ button: 'right', force: true });
  await expect(page.getByRole('menuitem')).toHaveText([/Entfernen\s+Daran arbeitet Janitor/, 'Nach Updates suchen', 'Ordner öffnen']);
});

test('a folder that does not open says so', async ({ page }) => {
  await open(page, { programs });
  await answerWith(page, { fail: { folder: 'missing' } });
  await row(page, 'Alpha').click({ button: 'right' });
  await entry(page, 'Ordner öffnen').click();
  await expect(page.getByRole('status')).toHaveText('Der Ordner liess sich nicht öffnen.');
});

test('a known update starts from the menu, otherwise the menu looks for one', async ({ page }) => {
  await open(page, { programs, updates: [sampleUpdate('Alpha', { program: 'hkcu:alpha' })], fail: { start: 'busy' } });
  await row(page, 'Notes').click({ button: 'right' });
  await entry(page, 'Nach Updates suchen').click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Updates');
  expect(await given(page, 'updates')).toHaveLength(1);
  await expect(page.locator('.rows .line')).toHaveCount(1);
  await page.getByRole('navigation').getByRole('button', { name: /Alle/ }).click();
  await row(page, 'Alpha').click({ button: 'right' });
  await entry(page, 'Auf 5.2 aktualisieren').click();
  expect(await given(page, 'startUpdate')).toEqual([['Sample.Alpha']]);
  await expect(page.getByRole('complementary')).toContainText('Janitor ist noch mit etwas anderem beschäftigt.');
  await send(page, 'run', sampleRun({ kind: 'update' }));
  await expect(page.getByRole('complementary').getByRole('heading')).toHaveText('Alpha wird aktualisiert');
});
