import { expect, test, type Page } from '@playwright/test';
import { answerWith, given, open, savedValue, send } from './helpers';
import { runItem, sampleManager, samplePackage, sampleRun } from './samples';
import { managed, managers, programs } from './states';

const row = (page: Page, key: string) => page.locator(`.manager[data-key="${key}"]`);
const right = (page: Page) => page.locator('#right');
const start = async (page: Page, fixture = {}) => {
  await open(page, { programs, ...managed, settings: { language: 'en' }, ...fixture });
  await page.getByRole('button', { name: 'Package managers' }).click();
  await row(page, 'npm').waitFor();
};
/** After a run, Rust has read the list of programs again. */
const readAgain = (page: Page) => send(page, 'reading', { stage: 'done', done: 0, total: 0, milliseconds: 1 });

test('says of each what it has, and one without an answer holds up nobody', async ({ page }) => {
  await start(page, { silent: { pip: 'slow' }, stuck: ['managerPackages uv'] });
  await expect(row(page, 'winget')).toContainText('Always on');
  await expect(row(page, 'winget').getByRole('switch')).toHaveCount(0);
  await expect(row(page, 'npm')).toContainText('4 packages, 1 update');
  await expect(row(page, 'pip')).toContainText('Does not answer');
  await expect(row(page, 'uv')).toContainText('Janitor is asking');
  await expect(row(page, 'cargo')).toContainText('1 package');
  await expect(row(page, 'scoop')).toContainText('Not installed');
  await expect(row(page, 'dotnet')).toContainText('Off');
  await expect(row(page, 'brew')).toContainText('No Linux on this PC');
  await row(page, 'pip').locator('.choose').click();
  await expect(right(page)).toContainText('Janitor gets no answer. It took too long to answer.');
  await answerWith(page, { silent: {} });
  await right(page).getByRole('button', { name: 'Try again' }).click();
  await expect(row(page, 'pip')).toContainText('2 packages, 1 update');
});

test('a switch is saved, and what is off is gone from everywhere', async ({ page }) => {
  await start(page);
  const npm = page.getByRole('switch', { name: 'npm', exact: true });
  await expect(npm).toHaveAttribute('aria-checked', 'true');
  await expect(page.locator('#sections')).toContainText(/Packages 9/);
  await npm.click();
  await expect(npm).toHaveAttribute('aria-checked', 'false');
  expect(await savedValue(page, 'managers')).toEqual({ npm: false });
  await expect(row(page, 'npm')).toContainText('Off');
  await expect(page.locator('#sections')).toContainText(/Packages 5/);
  await npm.click();
  expect(await savedValue(page, 'managers')).toEqual({ npm: true });
  await expect(row(page, 'npm')).toContainText('4 packages, 1 update');
});

test('one that is missing is installed, and then it is on', async ({ page }) => {
  await start(page);
  await row(page, 'pnpm').locator('.choose').click();
  await expect(right(page)).toContainText('Node.js comes along.');
  await right(page).getByRole('button', { name: 'Install pnpm' }).click();
  expect(await savedValue(page, 'managers')).toEqual({ pnpm: true });
  expect(await given(page, 'startInstall')).toEqual([['OpenJS.NodeJS.LTS', 'pnpm.pnpm']]);
  const items = [runItem('Node.js', { id: 'OpenJS.NodeJS.LTS', state: 'running' }), runItem('pnpm', { id: 'pnpm.pnpm' })];
  await send(page, 'run', sampleRun({ kind: 'install', items }));
  await expect(row(page, 'pnpm')).toContainText('Installing');
  await expect(page.getByRole('switch', { name: 'pnpm' })).toHaveAttribute('aria-disabled', 'true');
  await answerWith(page, { managers: managers.map((m) => (m.key === 'pnpm' ? sampleManager('pnpm', { there: true, on: true }) : m)) });
  await send(page, 'run', sampleRun({ kind: 'install', phase: 'done', current: null, items: items.map((i) => ({ ...i, state: 'done' as const })) }));
  await readAgain(page);
  await expect(row(page, 'pnpm')).toContainText('0 packages');
  await expect(page.getByRole('switch', { name: 'pnpm' })).toHaveAttribute('aria-checked', 'true');
});

test('if it cannot begin, the reason stands where it was clicked', async ({ page }) => {
  await start(page, { fail: { start: 'busy' } });
  await page.getByRole('switch', { name: 'Bun' }).click();
  await expect(right(page).getByRole('alert')).toBeVisible();
  await expect(row(page, 'bun')).toBeVisible();
});

test('Chocolatey asks first', async ({ page }) => {
  await start(page);
  const choco = page.getByRole('switch', { name: 'Chocolatey' });
  await choco.click();
  await expect(right(page)).toContainText('Switch it on anyway?');
  await expect(choco).toHaveAttribute('aria-checked', 'false');
  await right(page).getByRole('button', { name: 'Cancel' }).click();
  expect([await savedValue(page, 'managers'), await given(page, 'startInstall')]).toEqual([undefined, []]);
  await choco.click();
  await right(page).getByRole('button', { name: 'Install', exact: true }).click();
  expect(await given(page, 'startInstall')).toEqual([['Chocolatey.Chocolatey']]);
});

test('one that has disappeared can be installed again, and its updates are gone', async ({ page }) => {
  await start(page);
  await row(page, 'npm').locator('.choose').click();
  await expect(right(page).getByRole('button', { name: 'Show packages' })).toBeVisible();
  await answerWith(page, { managers: managers.map((m) => (m.key === 'npm' ? sampleManager('npm', { gets: ['OpenJS.NodeJS.LTS'] }) : m)) });
  await page.getByRole('button', { name: 'Check again' }).click();
  await expect(row(page, 'npm')).toContainText('Not installed');
  await expect(right(page).getByRole('button', { name: 'Install npm' })).toBeVisible();
  await expect(right(page).getByRole('button', { name: 'Show packages' })).toHaveCount(0);
});

test('removing one goes through the preview every program has', async ({ page }) => {
  await start(page);
  await row(page, 'npm').locator('.choose').click();
  await expect(right(page)).toContainText('Without npm, its 4 packages no longer work.');
  await expect(right(page)).toContainText('pnpm and the skills for Claude Code need it too.');
  await right(page).getByRole('button', { name: 'Remove Tool 0' }).click();
  await expect(right(page).locator('h2')).toHaveText('Tool 0');
  expect(await given(page, 'startRemove')).toEqual([]);
});

test('Scoop, the Store and Linux say what is special about them', async ({ page }) => {
  await start(page, { managers: managers.map((m) => (m.key === 'scoop' ? sampleManager('scoop', { there: true, on: true }) : m)) });
  await row(page, 'scoop').locator('.choose').click();
  await expect(right(page)).toContainText('Janitor does not remove Scoop');
  await expect(right(page).getByRole('button', { name: /^Remove/ })).toHaveCount(0);
  await row(page, 'store').locator('.choose').click();
  await expect(right(page)).toContainText('Microsoft learns the region of this PC');
  await row(page, 'brew').locator('.choose').click();
  await expect(row(page, 'brew').getByRole('switch')).toHaveCount(0);
  await right(page).getByRole('button', { name: 'Set up Linux' }).click();
  expect(await given(page, 'startInstall')).toEqual([['wsl:Ubuntu']]);
});

test('packages are chosen and removed, those of one manager alone as well', async ({ page }) => {
  await start(page);
  await row(page, 'npm').locator('.choose').click();
  await right(page).getByRole('button', { name: 'Show packages' }).click();
  // npm itself is not among them.
  await expect(page.locator('.rows .line')).toHaveCount(4);
  await page.locator('.line[data-id="npm:cowsay"]').click();
  await expect(right(page).locator('h2')).toHaveText('cowsay');
  await expect(right(page)).not.toContainText('Other programs may need it');
  await page.getByRole('button', { name: 'All 9' }).click();
  await page.locator('.line[data-id="pip:requests"]').click();
  await expect(right(page).locator('h2')).toHaveText('2 packages selected');
  await expect(right(page)).toContainText('With pip, programs share their parts.');
  await page.getByText('Show the commands').click();
  await expect(right(page).locator('pre')).toHaveText('uninstall npm:cowsay\nuninstall pip:requests');
  await right(page).getByRole('button', { name: 'Remove 2 packages' }).click();
  expect(await given(page, 'startUninstall')).toEqual([['npm:cowsay', 'pip:requests']]);
});

test('what is gone is no longer chosen, and what stayed can be tried again', async ({ page }) => {
  await start(page);
  await page.getByRole('button', { name: /^Packages \d+/ }).click();
  await page.locator('.line[data-id="npm:cowsay"]').click();
  await page.locator('.line[data-id="npm:eslint"]').click();
  await right(page).getByRole('button', { name: 'Remove 2 packages' }).click();
  const items = [runItem('cowsay', { id: 'npm:cowsay', state: 'running' as const }), runItem('eslint', { id: 'npm:eslint' })];
  await send(page, 'run', sampleRun({ kind: 'uninstall', items }));
  await expect(right(page)).toContainText('cowsay');
  await answerWith(page, { packages: { ...managed.packages, npm: managed.packages.npm.filter((p) => p.id !== 'npm:cowsay') } });
  await send(page, 'run', sampleRun({ kind: 'uninstall', phase: 'done', current: null, items: [{ ...items[0]!, state: 'done' }, { ...items[1]!, state: 'failed', note: 'said:npm error code EPERM' }] }));
  await readAgain(page);
  await expect(right(page)).toContainText('The answer was: npm error code EPERM');
  await right(page).getByRole('button', { name: 'Try again' }).click();
  expect((await given(page, 'startUninstall')).at(-1)).toEqual(['npm:eslint']);
});

test('without packages there is no such entry on the left', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en' } });
  await expect(page.locator('#sections')).not.toContainText('Packages');
});

test('getting npm does not look as if pnpm came too', async ({ page }) => {
  await start(page, { managers: [sampleManager('npm', { gets: ['OpenJS.NodeJS.LTS'] }), sampleManager('pnpm', { gets: ['OpenJS.NodeJS.LTS', 'pnpm.pnpm'] })] });
  await page.getByRole('switch', { name: 'npm', exact: true }).click();
  await send(page, 'run', sampleRun({ kind: 'install', items: [runItem('Node.js', { id: 'OpenJS.NodeJS.LTS', state: 'running' })] }));
  await expect(row(page, 'npm')).toContainText('Installing');
  await expect(row(page, 'pnpm')).toContainText('Not installed');
  await expect(page.getByRole('switch', { name: 'pnpm' })).toHaveAttribute('aria-checked', 'false');
});

test('a switch moves at once, and a second click does nothing', async ({ page }) => {
  await start(page, { stuck: ['start'] });
  const bun = page.getByRole('switch', { name: 'Bun' });
  await bun.click();
  await expect(bun).toHaveAttribute('aria-checked', 'true');
  await bun.click({ force: true });
  await send(page, 'run', sampleRun({ kind: 'install', items: [runItem('Bun', { id: 'Oven-sh.Bun', state: 'running' })] }));
  expect(await given(page, 'startInstall')).toHaveLength(1);
  await expect(right(page)).not.toContainText('Then install');
});

test('a package that comes back is not chosen for removal', async ({ page }) => {
  await start(page);
  await page.getByRole('button', { name: /^Packages \d+/ }).click();
  const cowsay = page.locator('.line[data-id="npm:cowsay"]');
  await cowsay.click();
  await answerWith(page, { packages: { ...managed.packages, npm: managed.packages.npm!.filter((p) => p.id !== 'npm:cowsay') } });
  await send(page, 'reading', { stage: 'registry', done: 0, total: 0, milliseconds: 1 });
  await readAgain(page);
  await expect(cowsay).toHaveCount(0);
  await answerWith(page, { packages: managed.packages });
  await send(page, 'reading', { stage: 'registry', done: 0, total: 0, milliseconds: 1 });
  await readAgain(page);
  await expect(cowsay.getByRole('checkbox')).not.toBeChecked();
});

test('what somebody built here is not said to come back', async ({ page }) => {
  await start(page, { managers: [sampleManager('npm'), sampleManager('cargo', { there: true, on: true })], packages: { cargo: [samplePackage('cargo:own-tool', { foreign: true })] } });
  await page.getByRole('button', { name: /^Packages \d+/ }).click();
  await page.locator('.line[data-id="cargo:own-tool"]').click();
  await expect(right(page)).toContainText('own-tool does not come from the registry. Janitor cannot get it back.');
  await expect(right(page)).not.toContainText('at any time');
});
