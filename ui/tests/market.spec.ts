import { expect, test } from '@playwright/test';
import { answerWith, calls, given, open, send } from './helpers';
import { runItem, sample, sampleRun } from './samples';
import { catalog, fromGithub } from './states';

const tile = (page: import('@playwright/test').Page, name: string | RegExp) => page.locator('.tiles').getByRole('checkbox', { name });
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
  await tile(page, /^Discord/).click();
  await expect(right).toContainText('Windows may ask');
  await tile(page, 'VLC').click();
  await expect(right).toContainText('Windows asks once');
  await expect(right).toContainText('A few apps may still ask');
  await page.getByText('Show the commands').click();
  await expect(right.locator('pre')).toHaveText(/--id Discord\.Discord [^\n]*agreements\n.*--id VideoLAN\.VLC .* --scope machine$/);
  await tile(page, /^Discord/).click();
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
  await shop(page, { found: [{ id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: 'Fire Works', version: '3', installed: null, scope: 'unknown', asksOnce: false, extra: null, program: null }] });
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
  await shop(page, { found: [{ id: 'Fire.Tool', name: 'Fire Tool', group: null, publisher: 'Fire Works', version: '3', installed: null, scope: 'unknown', asksOnce: false, extra: null, program: null }] });
  await page.keyboard.type('fire');
  await expect(tile(page, 'Firefox').first()).toBeVisible();
  await tile(page, 'Fire Tool').click();
  await expect(page.locator('#right h2')).toHaveText('Fire Tool');
  expect(await given(page, 'search')).toEqual(['fire']);
});

const listed = (n: number) => Array.from({ length: n }, (_, i) => ({ id: `Maker.App${i}`, name: `App ${i}`, group: null, publisher: 'Maker', version: '1', installed: null, scope: null, asksOnce: false, extra: null, program: null }));

test('says when there are more hits than it shows', async ({ page }) => {
  await shop(page, { found: listed(120), total: 1245 });
  await page.keyboard.type('app');
  await expect(page.locator('.market')).toContainText(/best 120 of 1.?245/);
});

test('every app and skill shows its own logo', async ({ page }) => {
  await shop(page);
  const broken = () => page.locator('.market .logo').evaluateAll((all) => all.filter((e) => !(e as HTMLImageElement).complete || !(e as HTMLImageElement).naturalWidth).length);
  for (const group of ['Browsers', 'Communication', 'Media', 'Design', 'Games', 'Office and notes', 'AI', 'Programming', 'Network and IT', 'Tools', "Developer's Choice", 'All']) {
    await page.locator('.filters').getByRole('button', { name: group, exact: true }).click();
    await expect(page.locator('.market .letter')).toHaveCount(0);
    await expect.poll(broken).toBe(0);
    expect(await page.locator('.market .logo').count()).toBeGreaterThan(5);
  }
  await page.getByRole('checkbox', { name: /^Pictures and sound/ }).click();
  await expect(page.locator('#right .picks .logo')).toHaveCount(5);
});

test('what is installed shows its picture from Windows if Janitor has no logo of it', async ({ page }) => {
  const [first, second, third] = listed(3);
  await shop(page, { programs: [sample('hkcu:a')], whole: [{ ...first!, installed: '1', program: 'hkcu:a' }, { ...second!, installed: '1' }, third!] });
  await page.getByRole('button', { name: 'Whole catalog' }).click();
  await expect(page.locator('.tiles .letter')).toHaveCount(3);
  await send(page, 'icons', [{ id: 'hkcu:a', plate: 'none' }]);
  await expect(page.locator('[data-id="Maker.App0"] img.icon')).toBeVisible();
  await expect(page.locator('.tiles .letter')).toHaveCount(2);
});

test('the whole catalog comes part by part, and what winget is asked about is only what was chosen', async ({ page }) => {
  const whole = listed(400);
  await shop(page, { whole, details: [{ ...whole[3]!, scope: 'machine', asksOnce: true }] });
  await page.getByRole('button', { name: 'Whole catalog' }).click();
  await expect(page.getByRole('heading', { name: '400 apps from A to Z' })).toBeVisible();
  await expect(tile(page, 'App 119')).toBeAttached();
  await tile(page, 'App 3').first().click();
  await expect(page.locator('#right')).toContainText('Windows asks once');
  expect(await given(page, 'details')).toEqual([['Maker.App3']]);
  for (const last of [239, 359, 399]) {
    await page.locator('.market .rows').evaluate((e) => e.scrollTo(0, e.scrollHeight));
    await expect(tile(page, `App ${last}`)).toBeAttached();
  }
  await expect(page.locator('.long > li')).toHaveCount(400);
  await expect(page.locator('.market [role=status]')).toHaveCount(0);
});

test("Developer's Choice stands above the groups, with the skills under it", async ({ page }) => {
  await shop(page);
  await expect(page.locator('.market h2')).toHaveText(['Collections', "Developer's Choice", 'Browsers', 'Communication', 'Media', 'Design', 'Games', 'Office and notes', 'AI', 'Programming', 'Network and IT', 'Tools']);
  const first = page.locator('.tiles').first();
  await expect(first.locator('b')).toHaveText([/^Zed/, 'Claude', 'Claude Code', 'Paper', 'Rustify', 'Americas Launcher', 'Superpowers', ...Array(5).fill(/./)]);
  await expect(first.locator('[data-id="skill:superpowers"]')).toContainText('Skill: Plan first');
  // Zed is on the page a second time. Both are the same app, and a range counts from the one that was clicked.
  const zed = page.locator('.tiles [data-id="ZedIndustries.Zed"]');
  await zed.last().click();
  await expect(page.locator('.tiles .tile.chosen')).toHaveCount(2);
  const next = page.locator('li:has(> [data-id="ZedIndustries.Zed"]) + li > button').last();
  await next.click({ modifiers: ['Shift'] });
  await expect(page.locator('#right h2')).toHaveText('2 apps selected');
  await page.getByRole('button', { name: 'Show all 21' }).first().click();
  await expect(page.locator('.market h2')).toHaveText(["Developer's Choice", 'Skills for Claude']);
  await expect(page.locator('.tiles').last().locator('li')).toHaveCount(15);
  await expect(page.locator('.tiles').last()).not.toContainText('Skill:');
});

test('a skill with a setup of its own only leads to its page', async ({ page }) => {
  await shop(page);
  await page.getByRole('button', { name: "Developer's Choice" }).click();
  const skills = page.locator('.tiles').last();
  await expect(skills.getByRole('checkbox')).toHaveCount(13);
  await expect(skills.locator('b')).toHaveText([...Array(13).fill(/./), 'gstack', 'Claude Mem']);
  const tile = skills.locator('[data-id="skill:claude-mem"]');
  await expect(tile).toHaveAttribute('data-tip', 'It has a setup of its own. A click opens the page on GitHub.');
  await tile.click();
  await expect(page.locator('#right h2')).toHaveText('Install apps');
});

test('a group shows its first apps, and all of them on a click', async ({ page }) => {
  await shop(page);
  const tools = catalog.filter((a) => a.group === 'tools').length;
  await expect(page.locator('.tiles').first().locator('li')).toHaveCount(12);
  await page.getByRole('button', { name: `Show all ${tools}` }).click();
  await expect(page.locator('.tiles li')).toHaveCount(tools);
  await expect(page.locator('.market .rows')).toHaveJSProperty('scrollTop', 0);
});

test('all collections end on the same line, whatever they have to say', async ({ page }) => {
  await shop(page);
  for (const width of [1600, 1240, 720])
    for (const language of ['de', 'en', 'fr', 'it'] as const) {
      await page.setViewportSize({ width, height: 700 });
      await page.evaluate((l) => window.__SPEAK__(l), language);
      const heights = await page.locator('.sets button').evaluateAll((all) => all.map((b) => [b.clientHeight, b.lastElementChild!.getBoundingClientRect().bottom - b.getBoundingClientRect().top]));
      expect(heights).toHaveLength(6);
      expect(new Set(heights.map(String)).size, `${language} ${width}: ${heights.join(' ')}`).toBe(1);
      // No row has a hole at its end.
      const columns = await page.locator('.sets').evaluate((e) => getComputedStyle(e).gridTemplateColumns.split(' ').length);
      expect(6 % columns).toBe(0);
    }
});

test('a collection shows in full what it had to cut off', async ({ page }) => {
  await shop(page);
  const names = page.getByRole('checkbox', { name: /^Gaming/ }).locator('.names');
  expect(await names.evaluate((e) => e.scrollWidth > e.clientWidth)).toBe(true);
  await names.hover();
  await expect(page.getByRole('tooltip')).toHaveText('Epic Games Launcher, GOG Galaxy, Discord, OBS Studio');
});

test('what comes from the page of its maker says so, and nothing about GitHub', async ({ page }) => {
  await shop(page);
  await page.getByRole('button', { name: "Developer's Choice" }).click();
  await tile(page, /^Paper/).first().click();
  const right = page.locator('#right');
  await expect(right).toContainText('Paper comes straight from its maker');
  await expect(right).not.toContainText('GitHub');
  await right.getByRole('button', { name: 'Open website' }).click();
  expect(await given(page, 'openHomepage')).toEqual(['web:paper.design']);
});

test('the search says how many apps there are, once that is known', async ({ page }) => {
  await shop(page);
  await expect(page.getByPlaceholder(/^Search more than 17\D000 apps$/)).toBeVisible();
  await shop(page, { size: 0 });
  await expect(page.getByPlaceholder('Search apps, for example Firefox')).toBeVisible();
});

test('what comes from GitHub says so, and opens its page', async ({ page }) => {
  await shop(page);
  const right = page.locator('#right');
  await page.keyboard.type('rustify');
  await tile(page, 'Rustify').click();
  await expect(right).toContainText('Rustify opens a window');
  await expect(right).toContainText('Microsoft has not checked it');
  await expect(right).not.toContainText('Windows may ask');
  await right.getByRole('button', { name: 'View on GitHub' }).click();
  expect(await given(page, 'openHomepage')).toEqual(['github:Davidonchik/rustify']);
  await tile(page, 'Rustify').click();
  await page.getByRole('button', { name: 'Clear search' }).click();
  await page.getByRole('button', { name: "Developer's Choice" }).click();
  await tile(page, 'Superpowers').click();
  await expect(right).toContainText('Skills may do whatever Claude Code may do');
  await page.getByText('Show the command').click();
  await expect(right.locator('pre')).toHaveText('claude plugin marketplace add anthropics/claude-plugins-official\nclaude plugin install superpowers@claude-plugins-official');
  await page.getByRole('button', { name: 'Install 1 app' }).click();
  expect(await given(page, 'startInstall')).toEqual([['skill:superpowers']]);
});

test('without Claude Code a skill leads to its page and cannot be chosen', async ({ page }) => {
  await shop(page, { catalog: [...catalog.filter((a) => !a.extra), ...fromGithub.map((a) => ({ ...a, extra: { ...a.extra!, can: false } }))] });
  await page.getByRole('button', { name: "Developer's Choice" }).click();
  await expect(page.locator('.market')).toContainText('This PC needs Claude Code and Git');
  // Claude Code itself is right above, so that is one click away.
  await expect(page.locator('.tiles').first().getByRole('checkbox', { name: 'Claude Code' })).toBeVisible();
  await expect(page.locator('.tiles').last().getByRole('checkbox')).toHaveCount(0);
  await page.locator('.tiles').getByRole('button', { name: 'Superpowers' }).click();
  expect(await given(page, 'openHomepage')).toEqual(['skill:superpowers']);
  await expect(page.locator('#right h2')).toHaveText('Install apps');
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
