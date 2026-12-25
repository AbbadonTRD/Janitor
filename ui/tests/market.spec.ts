import { expect, test } from '@playwright/test';
import { answerWith, calls, given, open, send } from './helpers';
import { runItem, sampleRun } from './samples';
import { catalog } from './states';

const tile = (page: import('@playwright/test').Page, name: string) => page.locator('.tiles').getByRole('checkbox', { name });
const shop = async (page: import('@playwright/test').Page, fixture = {}) => {
  await open(page, { catalog, settings: { language: 'en' }, ...fixture });
  await page.getByRole('button', { name: 'Install apps' }).click();
};

test('explains winget before anything is chosen', async ({ page }) => {
  await shop(page);
  await expect(page.locator('#right')).toContainText('For most apps, once is enough.');
  await page.getByText('What is winget?').click();
  await expect(page.locator('#right')).toContainText('made by Microsoft');
  await expect(page.locator('#right .button')).toHaveCount(0);
});

test('installs what was chosen, in one go', async ({ page }) => {
  await shop(page, { about: { text: 'A calm browser.', license: 'MPL-2.0', homepage: 'https://example.com/' } });
  await tile(page, 'Firefox').first().click();
  await expect(page.locator('#right')).toContainText('A calm browser.');
  await tile(page, 'VLC').click();
  await page.getByText('Show the commands').click();
  await expect(page.locator('#right pre')).toHaveText(/--id Mozilla\.Firefox .*\n.*--id VideoLAN\.VLC /);
  await answerWith(page, { run: sampleRun({ kind: 'install', items: [runItem('Firefox', { id: 'Mozilla.Firefox', state: 'running' }), runItem('VLC', { id: 'VideoLAN.VLC' })] }) });
  await page.getByRole('button', { name: 'Install 2 apps' }).click();
  expect(await given(page, 'startInstall')).toEqual([['Mozilla.Firefox', 'VideoLAN.VLC']]);
  await expect(page.locator('#right').getByRole('progressbar')).toBeVisible();
  await expect(tile(page, 'VLC')).toHaveAttribute('aria-disabled', 'true');
  await expect(tile(page, 'Steam').or(tile(page, 'Discord')).first()).not.toHaveAttribute('aria-disabled', 'true');
});

test('says how often Windows asks, and shows what really runs', async ({ page }) => {
  await shop(page);
  const right = page.locator('#right');
  await tile(page, 'Discord').click();
  await expect(right).toContainText('Windows may ask');
  await tile(page, 'VLC').click();
  await expect(right).toContainText('Windows asks once');
  await expect(right).toContainText('A few apps may still ask');
  await page.getByText('Show the commands').click();
  await expect(right.locator('pre')).toHaveText(/--id Discord\.Discord [^\n]*agreements\n.*--id VideoLAN\.VLC .* --scope machine$/);
  await tile(page, 'Discord').click();
  await expect(right).toContainText('After that everything runs by itself.');
});

test('what is there cannot be chosen, and a collection skips it', async ({ page }) => {
  await shop(page);
  await expect(tile(page, 'Steam')).toHaveCount(0);
  await page.getByRole('checkbox', { name: /^Gaming/ }).click();
  await expect(page.locator('#right h2')).toHaveText('4 apps selected');
  await page.getByRole('checkbox', { name: /^Gaming/ }).click();
  await expect(page.locator('#right h2')).toHaveText('Install apps');
});

test('what a search found is no longer chosen once it is installed', async ({ page }) => {
  await shop(page, { found: [{ id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: 'Fire Works', version: '3', installed: null, scope: 'unknown', asksOnce: false }] });
  await page.keyboard.type('fire');
  await tile(page, 'Fire Tool').click();
  await expect(page.locator('#right h2')).toHaveText('Fire Tool');
  const items = [runItem('Fire Tool', { id: 'Fire.Tool', state: 'running' })];
  await send(page, 'run', sampleRun({ kind: 'install', items }));
  await send(page, 'run', sampleRun({ kind: 'install', phase: 'done', current: null, items: [{ ...items[0]!, state: 'done' }] }));
  await expect(page.locator('#right h2')).toHaveText('Fire Tool is installed');
  await page.locator('#right').getByRole('button', { name: 'Back' }).click();
  await expect(page.locator('#right h2')).toHaveText('Install apps');
});

test('what was installed and removed again is not chosen by itself', async ({ page }) => {
  await shop(page);
  const there = catalog.map((a) => (a.id === 'VideoLAN.VLC' ? { ...a, installed: '1' } : a));
  await tile(page, 'VLC').click();
  await answerWith(page, { thinking: true });
  const items = [runItem('VLC', { id: 'VideoLAN.VLC', state: 'running' })];
  await send(page, 'run', sampleRun({ kind: 'install', items }));
  await send(page, 'run', sampleRun({ kind: 'install', phase: 'done', current: null, items: [{ ...items[0]!, state: 'done' }] }));
  // The person goes back before winget has answered.
  await page.locator('#right').getByRole('button', { name: 'Back' }).click();
  await answerWith(page, { catalog: there, thinking: false });
  await send(page, 'change', { added: [], changed: [], removed: [] });
  await expect(tile(page, 'VLC')).toHaveCount(0);
  await answerWith(page, { catalog });
  await send(page, 'change', { added: [], changed: [], removed: [] });
  await expect(tile(page, 'VLC')).not.toBeChecked();
  await tile(page, 'VLC').click();
  await expect(page.locator('#right h2')).toHaveText('VLC');
});

test('an old answer never takes away what was just clicked', async ({ page }) => {
  await shop(page);
  await tile(page, 'VLC').click();
  // winget still knows it from before it was removed.
  await answerWith(page, { catalog: catalog.map((a) => (a.id === 'VideoLAN.VLC' ? { ...a, installed: '1' } : a)) });
  await send(page, 'change', { added: [], changed: [], removed: [] });
  await expect(page.locator('#right h2')).toHaveText('Install apps');
  await answerWith(page, { catalog });
  await send(page, 'change', { added: [], changed: [], removed: [] });
  await expect(page.locator('#right h2')).toHaveText('VLC');
  await expect(tile(page, 'VLC')).toBeChecked();
});

test('a search also looks through the whole catalog', async ({ page }) => {
  await shop(page, { found: [{ id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: 'Fire Works', version: '3', installed: null, scope: 'unknown', asksOnce: false }] });
  await page.keyboard.type('fire');
  await expect(tile(page, 'Firefox').first()).toBeVisible();
  await tile(page, 'Fire Tool').click();
  await expect(page.locator('#right h2')).toHaveText('Fire Tool');
  expect(await given(page, 'search')).toEqual(['fire']);
});

test('shows the picked apps before winget answers', async ({ page }) => {
  await shop(page, { atOnce: catalog.map((a) => ({ ...a, version: null, publisher: null })), stuck: ['catalog'] });
  await expect(tile(page, 'VLC')).toBeVisible();
});

test('says what is wrong when nothing can be read or started', async ({ page }) => {
  await shop(page, { fail: { catalog: 'x' } });
  await expect(page.locator('.market')).toContainText('The apps could not be read.');
  await answerWith(page, { fail: { start: 'noWinget' } });
  await page.getByRole('button', { name: 'Check again' }).click();
  await tile(page, 'VLC').click();
  await page.getByRole('button', { name: 'Install 1 app' }).click();
  await expect(page.locator('#right [role=alert]')).toContainText('winget is missing');
});

if (process.env.SHOTS)
  for (const brightness of ['dark', 'light'] as const)
    for (const [width, height] of [[1240, 780], [720, 600]] as const)
      test(`pictures: market ${brightness} ${width}`, async ({ page }) => {
        await page.setViewportSize({ width, height });
        await shop(page, { settings: { language: 'en', brightness } });
        await expect(tile(page, 'VLC')).toBeVisible();
        await page.waitForTimeout(300);
        await page.screenshot({ path: `${process.env.SHOTS}/market-${brightness}-${width}.png` });
        await tile(page, 'Firefox').first().click();
        await tile(page, 'VLC').click();
        await page.waitForTimeout(300);
        await page.screenshot({ path: `${process.env.SHOTS}/market-chosen-${brightness}-${width}.png` });
      });

for (const [what, apps] of [['empty', []], ['full', catalog]] as const)
  test(`the catalog is asked once, also when it is ${what}`, async ({ page }) => {
    await shop(page, { catalog: apps });
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Install apps');
    await page.waitForTimeout(300);
    expect((await calls(page)).filter((c) => c === 'catalog')).toHaveLength(1);
  });

test('what is opened comes into sight, also in a narrow window', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await shop(page);
  await page.getByText('What is winget?').click();
  await expect(page.getByText('The app service of Windows')).toBeInViewport({ ratio: 1 });
});

test('the groups never lie over the apps, however many lines they need', async ({ page }) => {
  await shop(page);
  for (const width of [1240, 1024, 720])
    for (const language of ['de', 'en', 'fr', 'it'] as const) {
      await page.setViewportSize({ width, height: 700 });
      await page.evaluate((l) => window.__SPEAK__(l), language);
      const room = () =>
        page.evaluate(() => {
          const below = Math.max(...[...document.querySelectorAll('.market .filters button')].map((b) => b.getBoundingClientRect().bottom));
          const head = document.querySelector('.market .head')!.getBoundingClientRect().bottom;
          const first = document.querySelector('.market .rows > *')!.getBoundingClientRect().top;
          return Math.min(head - below, first - head);
        });
      await expect.poll(room, `${language} ${width}`).toBeGreaterThanOrEqual(0);
    }
});
