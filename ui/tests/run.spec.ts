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
  await expect(bar).toHaveAttribute('aria-valuenow', '0');
  await send(page, 'run', { ...run, live: { step: 'downloading', doneKb: 2048, totalKb: 8192 } });
  await expect(bar).toHaveAttribute('aria-valuenow', '20');
  await expect(bar).toHaveAttribute('aria-valuetext', '20%');
  await expect(right(page).locator('.now')).toContainText('2 MB of 8 MB');
  await send(page, 'run', { ...run, live: { step: 'installing', doneKb: 8192, totalKb: 8192 } });
  // The installer tells nothing, so from here on it says that it is an estimate.
  await expect(bar).toHaveAttribute('aria-valuetext', /^about (6[6-9]|7\d)%$/);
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

test('which program has its turn stands beside the number, above the bar', async ({ page }) => {
  await open(page, { programs, run: sampleRun({ kind: 'install' }), settings: { language: 'en' } });
  const box = async (what: string) => (await right(page).locator(`.progress ${what}`).boundingBox())!;
  const [share, count, bar] = [await box('.share'), await box('.count'), await box('.track')];
  expect(count.y + count.height).toBeLessThanOrEqual(bar.y);
  expect(count.y).toBeGreaterThanOrEqual(share.y);
  expect(Math.round(count.x + count.width)).toBe(Math.round(bar.x + bar.width));
});

const four = ['Alpha', 'Beta', 'Gamma', 'Delta'].map((name, i) => runItem(name, { state: i === 0 ? 'done' : i === 1 ? 'running' : 'waiting' }));
const second = sampleRun({ kind: 'update', current: 1, items: four, live: { step: 'downloading', doneKb: 159_744, totalKb: 424_960 } });

for (const place of ['#right', '#strip'])
  test(`the part of the app that has its turn stands out, without a stroke: ${place}`, async ({ page }) => {
    await open(page, { programs, run: second, settings: { language: 'en' } });
    if (place === '#strip') await page.getByRole('navigation').getByRole('button', { name: /History/ }).click();
    const track = page.locator(`${place} .track`);
    const seen = await track.evaluate((bar) => {
      const [box, turn] = [bar.getBoundingClientRect(), bar.querySelector('.turn')!.getBoundingClientRect()];
      return { turn: [(turn.x - box.x) / box.width, (turn.right - box.x) / box.width], strokes: bar.querySelectorAll('i').length };
    });
    expect(seen.strokes).toBe(0);
    expect(seen.turn[0]).toBeCloseTo(0.25, 2);
    expect(seen.turn[1]).toBeCloseTo(0.5, 2);
    await expect(page.locator(place)).toContainText('2 of 4');
  });

test('a download without numbers yet is called one, and the time shows that it goes on', async ({ page }) => {
  await open(page, { programs, run: { ...second, live: { step: 'downloading', doneKb: 0, totalKb: 0 } }, settings: { language: 'en' } });
  await expect(right(page).locator('.now')).toContainText('Downloading');
  await expect(right(page).locator('.now')).toContainText(/0:0\d/, { timeout: 9000 });
});

test('a file that is gone leads to the page of the maker, and trying again is no way out', async ({ page }) => {
  await open(page, { settings: { language: 'en' }, about: { text: null, license: null, homepage: 'https://example.com' } });
  await send(page, 'run', sampleRun({ kind: 'install', phase: 'done', current: null, items: [runItem('Alpha', { id: 'A.Alpha', state: 'failed', note: 'fileGone' }), runItem('MAME', { id: 'M.MAME', state: 'done', note: 'inFolder:C:\\Apps\\MAME' })] }));
  await expect(right(page)).toContainText('The maker no longer has this file at the address winget knows.');
  await expect(right(page)).toContainText('It is in C:\\Apps\\MAME.');
  await expect(right(page).getByRole('button', { name: 'Try again' })).toHaveCount(0);
  await right(page).getByRole('button', { name: "Maker's page" }).click();
  await expect.poll(() => given(page, 'openHomepage')).toEqual(['A.Alpha']);
  expect(await given(page, 'about')).toEqual(['A.Alpha']);
});
