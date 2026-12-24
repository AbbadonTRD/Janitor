import { expect, test, type Page } from '@playwright/test';
import { given, open, send } from './helpers';
import { runItem, sampleRun } from './samples';
import { catalog, programs, STATES } from './states';

const right = (page: Page) => page.getByRole('complementary');
const over = sampleRun({ kind: 'install', phase: 'done', current: null, items: [runItem('Alpha', { state: 'done' })] });
const row = (page: Page, name: string) => page.locator('.rows .line', { hasText: name });

test('the bar shows what winget really reports', async ({ page }) => {
  const run = sampleRun({ kind: 'install', items: [runItem('Alpha', { state: 'running' })] });
  await open(page, { programs, run, settings: { language: 'en' } });
  const bar = right(page).getByRole('progressbar');
  // Nobody knows anything yet, so no number is made up.
  await expect(bar).not.toHaveAttribute('aria-valuenow', /./);
  await send(page, 'run', { ...run, live: { step: 'downloading', doneKb: 2048, totalKb: 8192 } });
  await expect(bar).toHaveAttribute('aria-valuenow', '25');
  await expect(right(page).locator('.now')).toContainText('2 MB of 8 MB');
  await send(page, 'run', { ...run, live: { step: 'installing', doneKb: 8192, totalKb: 8192 } });
  await expect(bar).not.toHaveAttribute('aria-valuenow', /./);
  await expect(right(page).locator('.progress')).toContainText('The installer is working');
  // One app is named in the title, a list with the same name below would only repeat it.
  await expect(right(page).locator('.run li')).toHaveCount(0);
});

test('a result closes with the next click, and that click counts', async ({ page }) => {
  await open(page, { programs, run: over });
  await expect(right(page).getByRole('heading')).toHaveText('Alpha ist installiert');
  // Reading the result does not close it.
  await right(page).getByRole('heading').click();
  await expect(right(page).getByRole('heading')).toHaveText('Alpha ist installiert');
  await row(page, 'Alpha').click();
  await expect(row(page, 'Alpha').getByRole('checkbox')).toBeChecked();
  await expect(right(page).getByRole('heading')).toHaveText('Alpha');
  expect(await given(page, 'answer')).toEqual(['finish']);
});

test('another page closes the result too, a run that goes on moves to the bottom', async ({ page }) => {
  await open(page, { programs, run: over });
  await page.getByRole('navigation').getByRole('button', { name: /Updates/ }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Updates');
  await send(page, 'run', sampleRun());
  await page.getByRole('navigation').getByRole('button', { name: /Verlauf/ }).click();
  await expect(right(page).getByRole('heading')).toHaveText('Verlauf');
  await expect(page.locator('#strip')).toContainText('Alpha wird entfernt');
});

for (const state of ['done', 'installed', 'nothingSaved', 'spaceDone'])
  for (const width of [1240, 720])
    test(`a result has a way out: ${state} ${width}`, async ({ page }) => {
      await page.setViewportSize({ width, height: 780 });
      const { fixture, go } = STATES[state]!;
      await open(page, { programs, ...fixture });
      await go?.(page);
      await right(page).getByRole('button', { name: 'Zurück' }).click();
      await expect(page.locator('#right .back')).toHaveCount(0);
    });

test('the main button stays where it is while more about an app arrives', async ({ page }) => {
  await open(page, { programs, catalog, settings: { language: 'en' } });
  await page.getByRole('navigation').getByRole('button', { name: 'Install apps' }).click();
  await page.getByRole('checkbox', { name: /^VLC/ }).click();
  const y = () => page.locator('#right .button.main').evaluate((e) => e.getBoundingClientRect().y);
  const [title, button] = [(await page.locator('#right h2').boundingBox())!, await y()];
  // Only what is known from the start may stand above it.
  expect(button - title.y - title.height).toBeLessThan(24);
});
