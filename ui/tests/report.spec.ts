import { expect, test, type Page } from '@playwright/test';
import { calls, open, send } from './helpers';
import { runItem, sampleRun } from './samples';
import { programs, STATES } from './states';

const EN = { language: 'en' } as const;
const report = (page: Page) => page.locator('#sections').getByRole('button', { name: 'Report a problem' });
const field = (page: Page) => page.getByRole('textbox', { name: 'What happened' });
const main = (page: Page) => page.locator('#right .button.main');
/** What went to the browser last. */
const sent = async (page: Page) => (await page.evaluate(() => window.__CALLS__)).filter(([name]) => name === 'openReport').at(-1) as [string, string, string, string];
const broken = sampleRun({ phase: 'done', current: null, items: [runItem('Paint Box', { state: 'failed', note: 'exit:1603' }), runItem('Alpha', { state: 'done' })] });

test('a report is written, looked over and opened on GitHub', async ({ page }) => {
  await open(page, { programs, settings: EN });
  await report(page).click();
  // Without a word there is nothing to send, and no button that does nothing.
  await expect(page.locator('#right .button')).toHaveCount(0);
  await field(page).fill('The list stays empty.\nI only opened Janitor.');
  await expect(page.locator('#right')).toContainText('Anyone can read it there');
  // What goes along can be read word for word.
  await expect(page.locator('.report pre')).toContainText('Janitor 0.3.0, installed\nWindows 11 25H2 (26300.1)');
  await main(page).click();
  const [, title, text, rest] = await sent(page);
  expect(title).toBe('The list stays empty');
  expect(text).toBe('### What happened\nThe list stays empty.\nI only opened Janitor.');
  expect(rest).toContain('### Technical details\n```\nJanitor 0.3.0');
  expect(rest).toContain(await page.locator('.report pre').innerText());
  expect(rest).not.toContain('### Picture');
  await expect(page.locator('#right h2')).toHaveText('Now send it on GitHub');
  await page.getByRole('button', { name: 'Done' }).click();
  // The next one starts empty.
  await report(page).click();
  await expect(field(page)).toHaveValue('');
});

test('the technical details stay here when the person says so', async ({ page }) => {
  await open(page, { programs, settings: EN });
  await report(page).click();
  await field(page).fill('x');
  await page.getByRole('checkbox', { name: 'Send these along' }).uncheck();
  await main(page).click();
  expect((await sent(page))[3]).toBe('');
});

test('what is written stays while the person looks something up', async ({ page }) => {
  await open(page, { programs, settings: EN });
  await report(page).click();
  await field(page).fill('Half a sentence');
  await page.getByRole('button', { name: 'History' }).click();
  await report(page).click();
  await expect(field(page)).toHaveValue('Half a sentence');
});

test('a result that went wrong leads to a report that says so', async ({ page }) => {
  await open(page, { programs, settings: EN, run: broken });
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  await expect(field(page)).toHaveValue(/^Paint Box: .+1603/);
  // The picture shows the column with the result and nothing of the list.
  const width = await page.locator('.report img').evaluate((e: HTMLImageElement) => e.naturalWidth);
  expect(width).toBeLessThan(500);
  // Only the words of the person name a program.
  await expect(page.locator('.report pre')).toContainText('1 ownWindow: failed, exit:1603');
  await expect(page.locator('.report pre')).not.toContainText('Paint Box');
  // Their own words are never written over.
  await field(page).fill('My words');
  await page.getByRole('button', { name: 'All programs' }).click();
  await send(page, 'run', broken);
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  await expect(field(page)).toHaveValue(/^My words\n\nPaint Box: /);
});

test('nothing to report when the person stopped it or all went well', async ({ page }) => {
  for (const item of [runItem('Alpha', { state: 'done' }), runItem('Alpha', { state: 'failed', note: 'cancelled' })]) {
    await open(page, { programs, settings: EN, run: sampleRun({ phase: 'done', current: null, items: [item] }) });
    await expect(page.locator('#right h2')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Report this' })).toHaveCount(0);
  }
});

test('a picture: go there, take it, cut it, paste it', async ({ page }) => {
  await open(page, { programs, settings: EN });
  await report(page).click();
  await field(page).fill('x');
  await page.getByRole('button', { name: 'Add a picture' }).click();
  const bar = page.locator('#aim');
  await expect(bar).toContainText('Go to where the problem is');
  await page.getByRole('button', { name: 'All programs' }).click();
  await expect(bar).toBeVisible();
  await bar.getByRole('button', { name: 'Take the picture' }).click();
  await expect(page.locator('#right h2')).toHaveText('What should be seen?');
  // The bar itself is not in the way of the picture.
  expect(await page.evaluate(() => (window.__CALLS__.find(([name]) => name === 'capture') as unknown[])[1])).toBe(false);
  const shot = (await page.locator('.crop img').boundingBox())!;
  await page.mouse.move(shot.x + 40, shot.y + 40);
  await page.mouse.down();
  await page.mouse.move(shot.x + 40 + shot.width / 4, shot.y + 40 + shot.height / 4, { steps: 4 });
  await page.mouse.up();
  await main(page).click();
  const natural = await page.locator('.report img').evaluate((e: HTMLImageElement) => [e.naturalWidth, e.naturalHeight]);
  expect(natural[0]).toBeGreaterThan(300);
  expect(natural[0]).toBeLessThan(320);
  await main(page).click();
  // The picture is copied before the browser takes the front.
  const order = (await calls(page)).map((c) => c.split(' ')[0]).filter((c) => c === 'copyPicture' || c === 'openReport');
  expect(order).toEqual(['copyPicture', 'openReport']);
  expect((await sent(page))[3]).toContain('### Picture\n');
  await expect(page.locator('#right')).toContainText('Ctrl+V');
  await page.getByRole('button', { name: 'Show it as a file' }).click();
  expect(await calls(page)).toContain('showPicture');
});

test('the frame works with the keyboard, and Escape leads back', async ({ page }) => {
  const { fixture, go } = STATES['reportCrop']!;
  await open(page, { ...fixture, settings: EN });
  await go!(page);
  const cut = page.locator('.crop [role="application"]');
  await cut.focus();
  const before = (await page.locator('.crop .frame').boundingBox())!;
  await page.keyboard.press('Shift+ArrowLeft');
  const after = (await page.locator('.crop .frame').boundingBox())!;
  expect(after.width).toBeLessThan(before.width);
  await page.keyboard.press('Escape');
  await expect(field(page)).toBeVisible();
  await expect(page.locator('.report img')).toHaveCount(0);
});

test('a question of Windows is seen while somebody writes', async ({ page }) => {
  await open(page, { programs, settings: EN, run: sampleRun({ kind: 'update', items: [runItem('Alpha', { state: 'running' })] }) });
  await report(page).click();
  await field(page).pressSequentially('While it runs');
  await expect(page.locator('#strip')).toBeVisible();
  await send(page, 'outside', { asks: { file: 'setup.exe' }, others: false });
  await expect(page.locator('#right h2')).toHaveText('Click “Ja” in the Windows window');
  await expect(field(page)).toHaveValue('While it runs');
  // Also while a picture is about to be taken.
  await send(page, 'outside', { asks: null, others: false });
  await field(page).click();
  await page.getByRole('button', { name: 'Add a picture' }).click();
  await send(page, 'outside', { asks: { file: 'setup.exe' }, others: false });
  await expect(page.locator('#right h2')).toHaveText('Click “Ja” in the Windows window');
});

test('failures of the window go along without names', async ({ page }) => {
  await open(page, { programs, settings: EN, fail: { junk: 'no access to C:\\Users\\Sample\\x of "Paint Box"' } });
  await page.getByRole('button', { name: 'Free up space' }).click();
  await page.locator('.empty .button').waitFor();
  await report(page).click();
  await expect(page.locator('.report pre')).toContainText('junk: no access to C:\\…');
  await expect(page.locator('.report pre')).not.toContainText(/Sample|Paint/);
});

test('when the browser does not open, the report can still be copied', async ({ page }) => {
  await open(page, { programs, settings: EN, fail: { openReport: 'start:31' } });
  await report(page).click();
  await field(page).fill('x');
  await main(page).click();
  await expect(page.locator('#right [role="alert"]')).toContainText('github.com/AbbadonTRD/Janitor/issues');
  await page.getByRole('button', { name: 'Copy the report' }).click();
  await expect(page.locator('#right')).toContainText('The report is copied');
  const copied = (await page.evaluate(() => window.__CALLS__)).find(([name]) => name === 'copyText')![1] as string;
  expect(copied).toMatch(/^### What happened\nx\n\n### Technical details/);
});

const SENDS = { programs, settings: EN, reportInfo: { sends: true } } as const;
const contact = (page: Page) => page.getByRole('textbox', { name: 'How can you be reached? (optional)' });
const letters = async (page: Page) => (await page.evaluate(() => window.__CALLS__)).filter(([name]) => name === 'sendReport') as string[][];

test('with an address built in, the report goes straight to the maker', async ({ page }) => {
  await open(page, SENDS);
  await report(page).click();
  await expect(page.locator('#right .button')).toHaveCount(0);
  await field(page).fill('The list stays empty.\nI only opened Janitor.');
  await contact(page).fill('  me@example.org ');
  await expect(main(page)).toHaveText('Send');
  await expect(page.locator('#right')).toContainText('puts your text and the details on GitHub for everyone to read, without your name.');
  const shown = await page.locator('.report pre').innerText();
  expect(await letters(page)).toEqual([]);
  await main(page).click();
  await expect(page.locator('#right h2')).toHaveText('Thanks, it arrived');
  await expect(page.locator('#right')).toContainText('number 17');
  // The focus was on a button that is gone.
  await expect(page.locator('#right h2')).toBeFocused();
  const text = '### What happened\nThe list stays empty.\nI only opened Janitor.';
  expect(await letters(page)).toEqual([['sendReport', 'The list stays empty', text, `\n\n### Technical details\n\`\`\`\n${shown}\n\`\`\`\n`, 'me@example.org', null]]);
  expect(await calls(page)).not.toContain('copyPicture');
  // Nothing of it stays, and the next one begins empty.
  await expect(field(page)).toHaveValue('');
  await expect(contact(page)).toHaveValue('');
  await field(page).fill('Another one');
  await expect(main(page)).toHaveText('Send');
});

test('the picture is not pulled out of shape, whatever part of the window it shows', async ({ page }) => {
  await open(page, { ...SENDS, run: broken });
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  const image = page.locator('.report img');
  await image.waitFor();
  for (const [width, height] of [[1440, 900], [300, 900], [1600, 90], [40, 30]] as const) {
    const shown = await image.evaluate(async (node, [w, h]) => {
      const i = node as HTMLImageElement;
      const paper = Object.assign(document.createElement('canvas'), { width: w, height: h });
      i.src = paper.toDataURL();
      await i.decode();
      return i.clientWidth / i.clientHeight;
    }, [width, height] as const);
    expect(Math.abs(shown / (width / height) - 1), `${width} x ${height}`).toBeLessThan(0.03);
  }
});

test('the picture goes along by itself', async ({ page }) => {
  await open(page, { ...SENDS, run: broken });
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  await page.locator('.report img').waitFor();
  const shown = await page.locator('.report img').getAttribute('src');
  await main(page).click();
  await expect(page.locator('#right h2')).toHaveText('Thanks, it arrived');
  const [[, , , rest, , picture]] = (await letters(page)) as [string[]];
  expect(`data:image/png;base64,${picture}`).toBe(shown);
  expect(rest).not.toContain('### Picture');
  expect(await calls(page)).not.toContain('copyPicture');
  await expect(page.locator('.report img')).toHaveCount(0);
});

test('while it is on its way it cannot be sent twice', async ({ page }) => {
  await open(page, { ...SENDS, stuck: ['sendReport'] });
  await report(page).click();
  await field(page).fill('x');
  await main(page).dblclick();
  await expect(main(page)).toHaveText('Sending');
  await expect(main(page)).toHaveAttribute('aria-disabled', 'true');
  // A button that says it is off is clicked all the same.
  await main(page).click({ force: true });
  await page.getByRole('button', { name: 'Use my GitHub account' }).click({ force: true });
  expect(await letters(page)).toHaveLength(1);
  expect(await sent(page)).toBeUndefined();
});

for (const [code, says] of [['offline', 'cannot get through'], ['tooLarge', 'too large'], ['busy', 'in an hour'], ['server', 'takes nothing'], ['moon', 'takes nothing']] as const)
  test(`a report that did not arrive is still there: ${code}`, async ({ page }) => {
    await open(page, { ...SENDS, fail: { sendReport: code } });
    await report(page).click();
    await field(page).fill('My words');
    await contact(page).fill('me');
    await main(page).click();
    await expect(page.locator('#right [role="alert"]')).toContainText(says);
    await expect(field(page)).toHaveValue('My words');
    await expect(contact(page)).toHaveValue('me');
    await expect(main(page)).toHaveText('Send');
    // The other ways out are still open.
    await page.getByRole('button', { name: 'Copy the report' }).click();
    await expect(page.locator('#right')).toContainText('The report is copied');
    await page.getByRole('button', { name: 'Use my GitHub account' }).click();
    await expect(page.locator('#right h2')).toHaveText('Now send it on GitHub');
  });

test('how somebody can be reached is only for the maker', async ({ page }) => {
  await open(page, SENDS);
  await report(page).click();
  await field(page).fill('x');
  await contact(page).fill('me@example.org');
  await page.getByRole('button', { name: 'Copy the report' }).click();
  await page.getByRole('button', { name: 'Use my GitHub account' }).click();
  await expect(page.locator('#right h2')).toHaveText('Now send it on GitHub');
  const others = (await page.evaluate(() => window.__CALLS__)).filter(([name]) => name === 'openReport' || name === 'copyText');
  expect(others).toHaveLength(2);
  expect(JSON.stringify(await page.evaluate(() => window.__CALLS__))).not.toContain('example.org');
  // Without that way nobody is even asked.
  await open(page, { programs, settings: EN });
  await report(page).click();
  await expect(field(page)).toBeVisible();
  await expect(contact(page)).toHaveCount(0);
});

test('nothing can be sent before all of it can be read', async ({ page }) => {
  await open(page, { ...SENDS, run: broken, stuck: ['reportInfo'] });
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  await expect(page.locator('#right h2')).toHaveText('Ready to send');
  await expect(page.locator('#right')).toContainText('collecting the details');
  await expect(page.locator('#right .button')).toHaveCount(0);
});

test('when the details do not come, GitHub is still there', async ({ page }) => {
  await open(page, { programs, settings: EN, fail: { reportInfo: 'broken' } });
  await report(page).click();
  await field(page).fill('x');
  await expect(main(page)).toHaveText('Open on GitHub');
});

test('after a crash the next start offers a report, once', async ({ page }) => {
  await open(page, { programs, settings: EN, crashed: true });
  await expect(page.locator('#right .notes')).toContainText('Janitor closed by itself last time.');
  await page.locator('#right .notes').getByRole('button', { name: 'Report this' }).click();
  await expect(field(page)).toHaveValue('Janitor closed by itself last time.');
  await page.getByRole('button', { name: 'All programs' }).click();
  await expect(page.locator('#right .notes')).not.toContainText('closed by itself');
});

test('who had the files open stays out of the report', async ({ page }) => {
  const items = [runItem('Alpha', { state: 'failed', removal: null, note: 'installer:Secret Game' }), runItem('Beta', { state: 'failed', removal: null, note: 'exit:1603' })];
  await open(page, { settings: { language: 'en' }, run: sampleRun({ kind: 'update', phase: 'done', current: null, items }) });
  await expect(page.locator('#right')).toContainText('Secret Game');
  await page.locator('#right').getByRole('button', { name: 'Report this' }).click();
  await expect(page.locator('#what')).toHaveValue(/Alpha.*installer stopped with an error/);
  await expect(page.locator('#what')).toHaveValue(/1603/);
  await expect(page.locator('#what')).not.toHaveValue(/Secret Game/);
  await expect(page.locator('.report')).not.toContainText('Secret Game');
});

test('a start that failed can be reported from there', async ({ page }) => {
  await open(page, { programs: [{}] as never }, 'page');
  const button = page.locator('.failed .button');
  await button.click();
  const [, title, , rest] = await sent(page);
  expect(title).toBe('Janitor did not start');
  expect(rest).toContain('### Technical details');
});

test('a start that failed is collected only once, however often somebody clicks', async ({ page }) => {
  await open(page, { programs: [{}] as never, stuck: ['reportInfo'] }, 'page');
  await page.locator('.failed .button').click();
  await expect(page.locator('.failed .button')).toHaveAttribute('aria-disabled', 'true');
  await page.locator('.failed .button').click({ force: true });
  expect((await calls(page)).filter((name) => name === 'openReport')).toEqual([]);
});

test('a start that failed can be sent as well, after a look at it', async ({ page }) => {
  await open(page, { programs: [{}] as never, reportInfo: { sends: true } }, 'page');
  await page.locator('.failed .button').click();
  const shown = await page.locator('.failed pre').innerText();
  expect(shown).toContain('Janitor did not start.');
  expect(shown).toContain('Janitor 0.3.0, installed');
  expect(await letters(page)).toEqual([]);
  await page.locator('.failed .button.main').click();
  await expect(page.locator('.failed')).toContainText('17');
  const [[, title, text, rest, reach, picture]] = (await letters(page)) as [string[]];
  expect([title, text! + rest!, reach, picture]).toEqual(['Janitor did not start', shown, '', null]);
  await expect(page.locator('.failed .button')).toHaveCount(0);
});
