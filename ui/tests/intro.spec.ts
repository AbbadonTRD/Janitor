import { expect, test, type Page } from '@playwright/test';
import { calls, open, saved, savedValue, send } from './helpers';
import { sampleRun } from './samples';
import { programs } from './states';

const card = (page: Page) => page.getByRole('dialog');
const press = (page: Page, name: string) => card(page).getByRole('button', { name, exact: true }).click();
const box = async (page: Page, what: string) => (await page.locator(what).first().boundingBox())!;
const first = { programs, settings: { introSeen: false } };

test('the first start shows the real places one after the other', async ({ page }) => {
  await open(page, { ...first, origin: 'new' });
  await expect(card(page).getByRole('heading')).toHaveText('Willkommen bei Janitor');
  await expect(card(page).getByRole('button', { name: 'Zeig mir' })).toBeFocused();
  await press(page, 'Zeig mir');
  for (const [i, [title, place]] of ([['Deine Programme', '.rows .line'], ['Zuerst sehen, dann entfernen', '#right'], ['Updates', '#sections [aria-pressed="true"]'], ['Apps installieren', '#sections [aria-pressed="true"]'], ['Platz schaffen', '#sections [aria-pressed="true"]']] as const).entries()) {
    await expect(card(page).getByRole('heading')).toHaveText(title);
    await expect(card(page)).toContainText(`${i + 1} von 5`);
    // It never lies over what is next to the place, its line is 2 wide.
    await expect.poll(async () => {
      const [r, p] = [await box(page, '.ring'), await box(page, place)];
      return [r.x - p.x, r.y - p.y, p.x + p.width - r.x - r.width].map(Math.round);
    }).toEqual([2, 2, 2]);
    const [ring, own] = [await box(page, '.ring'), await box(page, '.intro .card')];
    expect(own.x >= ring.x + ring.width || own.x + own.width <= ring.x || own.y >= ring.y + ring.height || own.y + own.height <= ring.y).toBe(true);
    if (i < 4) await press(page, 'Weiter');
  }
  expect(await saved(page)).not.toContain('introSeen');
  await press(page, 'Fertig');
  await expect(card(page)).toHaveCount(0);
  expect(await savedValue(page, 'introSeen')).toBe(true);
  await expect(page.getByRole('navigation').getByRole('button', { name: /Alle/ })).toBeFocused();
});

test('back goes one place back', async ({ page }) => {
  await open(page, first);
  await press(page, 'Zeig mir');
  await expect(card(page).getByRole('button', { name: 'Zurück' })).toHaveCount(0);
  await press(page, 'Weiter');
  await press(page, 'Zurück');
  await expect(card(page).getByRole('heading')).toHaveText('Deine Programme');
});

for (const [how, leave] of [
  ['skipped', (page: Page) => press(page, 'Ohne Einführung')],
  ['escape', (page: Page) => page.keyboard.press('Escape')],
  ['closed later', async (page: Page) => (await press(page, 'Zeig mir'), await press(page, 'Einführung beenden'))],
] as const)
  test(`ends at any time: ${how}`, async ({ page }) => {
    await open(page, first);
    await leave(page);
    await expect(card(page)).toHaveCount(0);
    expect(await savedValue(page, 'introSeen')).toBe(true);
    await page.locator('.rows .line').first().click();
    await expect(page.getByRole('complementary').getByRole('heading')).toHaveText('Space Farm');
  });

test('nothing behind it can be reached', async ({ page }) => {
  await open(page, first);
  await press(page, 'Zeig mir');
  for (let i = 0; i < 8; i++) {
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => document.activeElement === document.body || !!document.activeElement!.closest('.intro'))).toBe(true);
  }
  const { x, y } = await box(page, '.rows .line');
  await page.mouse.click(x + 40, y + 10);
  await page.keyboard.type('alpha');
  await expect(page.getByRole('checkbox', { checked: true, includeHidden: true })).toHaveCount(0);
  await expect(page.locator('input[type="search"]')).toHaveValue('');
  // The window itself still listens to the mouse.
  await page.getByRole('button', { name: 'Minimieren' }).click();
  expect((await calls(page)).join()).toContain('minimize');
});

test('it comes once, not without a place to remember it, and not over a run', async ({ page }) => {
  await open(page, { programs });
  await expect(card(page)).toHaveCount(0);
  await open(page, { ...first, origin: 'locked' });
  await expect(card(page)).toHaveCount(0);
  await open(page, { ...first, run: sampleRun() });
  await expect(card(page)).toHaveCount(0);
  await page.getByRole('navigation').getByRole('button', { name: 'Einstellungen' }).click();
  await expect(page.getByRole('button', { name: 'Einführung starten' })).toBeDisabled();
});

test('the settings start it again and it leads back there', async ({ page }) => {
  await open(page, { programs });
  await page.getByRole('navigation').getByRole('button', { name: 'Einstellungen' }).click();
  await page.getByRole('button', { name: 'Einführung starten' }).click();
  await press(page, 'Zeig mir');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Einstellungen');
  expect(await saved(page)).not.toContain('introSeen');
});

test('a ring around the button only for people with the keyboard', async ({ page }) => {
  await open(page, first);
  const line = () => card(page).getByRole('button', { name: 'Zeig mir' }).evaluate((e) => getComputedStyle(e).outlineStyle);
  expect(await line()).toBe('none');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  expect(await line()).toBe('solid');
  await page.mouse.click(5, 300);
  await card(page).getByRole('button', { name: 'Zeig mir' }).focus();
  expect(await line()).toBe('none');
});

test('a run ends it, and it comes another time', async ({ page }) => {
  await open(page, first);
  await expect(card(page)).toHaveCount(1);
  await send(page, 'run', sampleRun());
  await expect(card(page)).toHaveCount(0);
  await expect(page.getByRole('complementary')).toBeVisible();
  expect(await saved(page)).not.toContain('introSeen');
});
