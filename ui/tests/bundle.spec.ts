import { expect, test, type Page } from '@playwright/test';
import type { CatalogApp } from '../src/bridge/types.ts';
import { answerWith, given, open, savedValue, send } from './helpers';
import { runItem, sample, sampleManager, samplePackage, sampleRun } from './samples';

const app = (id: string, name: string, more: Partial<CatalogApp> = {}): CatalogApp => ({ id, name, group: null, publisher: null, version: '1.0', installed: null, scope: 'user', asksOnce: false, extra: null, program: null, ...more });
const opened = { apps: [app('Mozilla.Firefox', 'Firefox', { scope: 'machine', asksOnce: true }), app('Discord.Discord', 'Discord', { installed: '1.0' }), app('scoop:hexyl', 'hexyl'), app('brew:wget', 'wget')] };
const managers = [sampleManager('scoop', { gets: ['scoop:scoop'] }), sampleManager('brew', { gets: ['wsl:Ubuntu'], needs: 'linux' })];
const base = { settings: { language: 'en' as const }, catalog: [app('Git.Git', 'Git', { group: 'code' }), app('Zed.Zed', 'Zed', { group: 'code' })], managers, opened };

const start = async (page: Page, fixture = {}) => {
  await open(page, { ...base, ...fixture });
  await page.getByRole('button', { name: 'Install apps' }).click();
};
const choose = async (page: Page, item: string | RegExp) => {
  await page.getByRole('button', { name: 'App list' }).click();
  await page.getByRole('menuitem', { name: item }).click();
};
const openFile = async (page: Page, name = 'my-apps.ubundle', text = '{"packages":[]}') => {
  const chooser = page.waitForEvent('filechooser');
  await choose(page, 'Open list');
  await (await chooser).setFiles({ name, mimeType: 'application/json', buffer: Buffer.from(text) });
};
const line = (page: Page, id: string) => page.locator(`.line[data-id="${id}"]`);

test('a list from a file shows what is missing and installs it in one go', async ({ page }) => {
  await start(page);
  await openFile(page);
  await expect(page.getByRole('heading', { name: 'App list' })).toBeVisible();
  await expect(page.locator('.bar')).toContainText('my-apps.ubundle, 4 apps');
  await expect(line(page, 'Mozilla.Firefox')).toContainText(/Firefox.*winget.*1\.0.*Will be installed/);
  await expect(line(page, 'Discord.Discord')).toContainText('Already here');
  await expect(line(page, 'brew:wget')).toContainText(/Homebrew.*Needs Linux/);
  const right = page.locator('#right');
  await expect(right.getByRole('heading', { level: 2 })).toHaveText('3 of 4 apps are missing here');
  await expect(right).toContainText('Scoop comes along');
  await expect(right).toContainText('Windows asks once');
  await right.getByRole('button', { name: 'Install 2 apps' }).click();
  // The missing manager is the first in the run, and from then on it is switched on.
  expect(await given(page, 'startInstall')).toEqual([['scoop:scoop', 'Mozilla.Firefox', 'scoop:hexyl']]);
  expect(await savedValue(page, 'managers')).toMatchObject({ scoop: true });
  expect(await given(page, 'openList')).toEqual(['{"packages":[]}']);
});

test('what somebody leaves out is not installed, and its manager stays away as well', async ({ page }) => {
  await start(page);
  await openFile(page);
  await line(page, 'scoop:hexyl').getByRole('checkbox').click();
  await expect(line(page, 'scoop:hexyl')).toContainText('You leave it out');
  await expect(page.locator('#right')).not.toContainText('Scoop comes along');
  // What cannot be installed has no box to tick.
  await expect(line(page, 'Discord.Discord').getByRole('checkbox')).toHaveCount(0);
  await page.locator('#right').getByRole('button', { name: 'Install 1 app' }).click();
  expect(await given(page, 'startInstall')).toEqual([['Mozilla.Firefox']]);
});

test('says what it left out of the file, and that it runs no commands', async ({ page }) => {
  await start(page, { opened: { ...opened, ignored: ['Strange Thing'], commands: true } });
  await openFile(page);
  const right = page.locator('#right');
  await expect(right).toContainText('There are commands in the file');
  await expect(right).toContainText('It never runs the commands');
  await expect(right).toContainText('Strange Thing');
  await right.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('searchbox')).toBeVisible();
});

test('the menu ends where its button ends', async ({ page }) => {
  await start(page);
  const button = page.getByRole('button', { name: 'App list' });
  await button.click();
  const [a, b] = [(await button.boundingBox())!, (await page.getByRole('menu').boundingBox())!];
  expect(Math.abs(a.x + a.width - (b.x + b.width))).toBeLessThan(1);
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();
});

test('a file that is no list gets a sentence and another try', async ({ page }) => {
  await start(page, { fail: { openList: 'notAList' } });
  await openFile(page, 'holiday.json', 'x');
  const right = page.locator('#right');
  await expect(right).toContainText('The list could not be opened.');
  await expect(right).toContainText('This is not a list of apps.');
  await expect(page.getByRole('searchbox')).toBeVisible();
  const again = page.waitForEvent('filechooser');
  await right.getByRole('button', { name: 'Another file' }).click();
  await again;
});

test('saves all apps, or only the chosen ones, and says which stay behind', async ({ page }) => {
  await start(page, { saved: { file: 'My apps.ubundle', apps: 12, left: ['Old Tool'], silent: ['npm'], off: [] } });
  await choose(page, 'Save all my apps');
  const right = page.locator('#right');
  await expect(right.getByRole('heading', { level: 2 })).toHaveText('12 apps saved');
  await expect(right).toContainText('In My apps.ubundle.');
  await expect(right).toContainText('Janitor found no package for these: Old Tool.');
  await expect(right).toContainText('No answer from npm.');
  // Whoever goes on needs no click to get rid of it.
  await page.locator('.tile[data-id="Git.Git"]').first().click();
  await expect(right.getByRole('heading', { level: 2 })).toHaveText('Git');
  await choose(page, 'Save the 1 I selected');
  expect(await given(page, 'saveList')).toEqual([[], ['Git.Git']]);
});

test('no file chosen changes nothing, and a full disk is told', async ({ page }) => {
  await start(page, { saved: null });
  await choose(page, 'Save all my apps');
  await expect.poll(() => given(page, 'saveList')).toHaveLength(1);
  await expect(page.locator('#right')).toContainText('Install apps');
  await start(page, { fail: { saveList: 'disk full' } });
  await choose(page, 'Save all my apps');
  await expect(page.locator('#right')).toContainText('The list could not be saved.');
});

test('after the run, the open list knows what is there', async ({ page }) => {
  await start(page);
  await openFile(page);
  await page.evaluate(() => (window.__FIXTURE__.opened!.apps![0]!.installed = '1.0'));
  await send(page, 'run', sampleRun({ kind: 'install', phase: 'done', current: null }));
  // Somebody looks at something else meanwhile.
  await page.getByRole('button', { name: 'History' }).click();
  await send(page, 'change', { added: [sample('hkcu:Firefox')], changed: [], removed: [] });
  await page.getByRole('button', { name: 'Install apps' }).click();
  await expect(line(page, 'Mozilla.Firefox')).toContainText('Already here');
});

const right = (page: Page) => page.locator('#right');

test('opening a list says so, and whoever goes on meanwhile is left alone', async ({ page }) => {
  await start(page, { stuck: ['openList'] });
  await openFile(page);
  await expect(right(page)).toContainText('Janitor is reading the list.');
  await page.locator('.tile[data-id="Git.Git"]').first().click();
  await expect(right(page).getByRole('heading', { level: 2 })).toHaveText('Git');
});

test('a list never switches Chocolatey on without a yes', async ({ page }) => {
  await start(page, { managers: [sampleManager('scoop', { there: true }), sampleManager('choco', { there: true })], opened: { apps: [app('choco:foo', 'foo', { scope: 'machine', asksOnce: true }), app('scoop:hexyl', 'hexyl')] } });
  await openFile(page);
  await expect(right(page)).toContainText('Janitor switches on Scoop and Chocolatey');
  const go = right(page).getByRole('button', { name: 'Install 2 apps' });
  await go.click();
  await expect(right(page).getByRole('alert')).toContainText('scripts with admin rights');
  expect([await given(page, 'startInstall'), await savedValue(page, 'managers')]).toEqual([[], undefined]);
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(right(page).getByRole('alert')).toHaveCount(0);
  await go.click();
  await right(page).getByRole('button', { name: 'Switch on' }).click();
  expect(await given(page, 'startInstall')).toEqual([['choco:foo', 'scoop:hexyl']]);
  expect(await savedValue(page, 'managers')).toEqual({ choco: true, scoop: true });
});

const skill = (more = {}) => app('skill:x', 'Superpowers', { group: 'skills', extra: { page: 'https://github.com/a/b', can: false, needs: ['Anthropic.ClaudeCode', 'Git.Git'], window: false, commands: ['claude plugin install x'], ...more } });

test('a skill in a list brings what it needs, or uses what the list has', async ({ page }) => {
  await start(page, { opened: { apps: [skill(), app('Git.Git', 'Git')] } });
  await openFile(page);
  await expect(line(page, 'skill:x')).toContainText(/GitHub.*Will be installed/);
  await expect(right(page)).toContainText('Claude Code comes along');
  await expect(right(page)).not.toContainText('Git comes along');
  await right(page).getByRole('button', { name: 'Install 2 apps' }).click();
  expect(await given(page, 'startInstall')).toEqual([['Git.Git', 'Anthropic.ClaudeCode', 'skill:x']]);
});

test('one that only has a page leads there', async ({ page }) => {
  await start(page, { opened: { apps: [skill({ needs: [], commands: [] })] } });
  await openFile(page);
  await line(page, 'skill:x').getByRole('button', { name: 'View on GitHub' }).click();
  expect(await given(page, 'openHomepage')).toEqual(['skill:x']);
});

test('what is being installed cannot be started a second time', async ({ page }) => {
  await start(page, { opened: { apps: [app('Git.Git', 'Git'), app('Zed.Zed', 'Zed')] } });
  await openFile(page);
  await right(page).getByRole('button', { name: 'Install 2 apps' }).click();
  await send(page, 'run', sampleRun({ kind: 'install', items: [runItem('Git', { id: 'Git.Git', state: 'running' }), runItem('Zed', { id: 'Zed.Zed' })] }));
  await page.getByRole('button', { name: 'History' }).click();
  await page.getByRole('button', { name: 'Install apps' }).click();
  await expect(line(page, 'Git.Git')).toContainText('working on it');
  await expect(right(page).getByRole('button', { name: /^Install/ })).toHaveCount(0);
  await expect(right(page)).not.toContainText('Starts by itself');
});

test('the saved list says why something is not in it', async ({ page }) => {
  await start(page, { saved: { file: 'My apps.ubundle', apps: 12, left: ['Old Tool'], silent: ['winget'], off: ['choco'] } });
  await choose(page, 'Save all my apps');
  await expect(right(page)).toContainText('Switched off, so nothing of it is in the list: Chocolatey.');
  await expect(right(page)).toContainText('No answer from winget.');
  await expect(right(page)).toContainText('Janitor found no package for these: Old Tool.');
});

test('the open list also follows the packages of the managers', async ({ page }) => {
  const npm = sampleManager('npm', { there: true, on: true });
  await start(page, { managers: [npm], opened: { apps: [app('npm:cowsay', 'cowsay')] } });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await openFile(page);
  await expect(line(page, 'npm:cowsay')).toContainText('Will be installed');
  await answerWith(page, { packages: { npm: [samplePackage('npm:cowsay')] }, opened: { apps: [app('npm:cowsay', 'cowsay', { installed: '1.0' })] } });
  await send(page, 'reading', { stage: 'registry', done: 0, total: 0, milliseconds: 1 });
  await send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });
  await expect(line(page, 'npm:cowsay')).toContainText('Already here');
});

test('a list that was closed does not come back, and the keyboard stays where the button is', async ({ page }) => {
  await start(page);
  await openFile(page);
  await expect(page.getByRole('heading', { name: 'App list', level: 1 })).toBeFocused();
  await answerWith(page, { late: { openList: 500 } });
  await send(page, 'change', { added: [sample('hkcu:Firefox')], changed: [], removed: [] });
  await expect.poll(() => given(page, 'openList')).toHaveLength(2);
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByRole('button', { name: 'App list' })).toBeFocused();
  await page.waitForTimeout(700);
  await expect(page.getByRole('searchbox')).toBeVisible();
});

test('leaving while a file is being read throws no list at anybody later', async ({ page }) => {
  await start(page, { late: { openList: 500 } });
  await openFile(page);
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  await page.waitForTimeout(700);
  await expect(page.getByRole('searchbox')).toBeVisible();
});
