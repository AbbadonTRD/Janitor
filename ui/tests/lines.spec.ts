import { expect, test } from '@playwright/test';
import { calls, open, savedValue } from './helpers';
import { runItem, sampleRun } from './samples';
import { catalog, programs, STATES } from './states';

const SIZES = [{ width: 1240, height: 780 }, { width: 900, height: 680 }, { width: 720, height: 600 }];
/** More text than any window has room for. */
const LONG = ['everyNote', 'updated'];

/** Every edge that can be seen stands on the line of its column or at the end of the column, never in between. */
for (const [name, { fixture, go }] of Object.entries(STATES).filter(([name]) => !name.startsWith('intro')))
  test(`one line on both sides: ${name}`, async ({ page }) => {
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await open(page, { programs, settings: { language: 'de' }, ...fixture });
      await go?.(page);
      for (const language of ['de', 'fr'] as const) {
        await page.evaluate((l) => window.__SPEAK__(l), language);
        const bad = await page.evaluate((long) => {
          const LINE = 20;
          const out: string[] = [];
          const near = (a: number, b: number) => Math.abs(a - b) <= 1;
          const say = (what: string, e: Element) => out.push(`${what}: ${e.className} ${e.textContent!.trim().slice(0, 40)}`);
          const seen = (all: string) => [...document.querySelectorAll<HTMLElement>(all)].filter((e) => e.checkVisibility() && e.offsetWidth);
          const middle = document.querySelector('#middle')!.getBoundingClientRect();
          for (const row of seen('.rows > :is(.line, .entry)')) {
            const { left, right } = row.getBoundingClientRect();
            if (!near(left, middle.left) || !near(right, middle.right)) say('row ends early', row);
          }
          for (const first of seen('#middle .bar > :first-child, .rows .line:first-child input, .rows .entry:first-child > :first-child, .settings > :not(.colors), .titles > :first-child, .market .rows h2'))
            if (!near(first.getBoundingClientRect().left, middle.left + LINE)) say('starts off the line', first);
          for (const last of seen('#middle .bar > :last-child:not(:first-child), .switch')) if (!near(last.getBoundingClientRect().right, middle.right - LINE)) say('ends off the line', last);
          const pane = document.querySelector('#right');
          if (pane?.checkVisibility()) {
            const box = pane.getBoundingClientRect();
            const [from, to] = [box.left + LINE, box.right - LINE];
            for (const e of seen('#right :is(h2, p, .button, .notice, .track, li, b, .link, .back, .mark svg)')) {
              const { left, right } = e.getBoundingClientRect();
              if (left < from - 2 || right > to + 2) say(`over the line by ${Math.round(Math.max(from - left, right - to))}`, e);
            }
            for (const e of seen('#right h2, #right > .body > .notice, #right .run b, #right .back')) {
              const inHead = pane.matches('.narrow *') && e.closest('.do, .run');
              if (!inHead && !near(e.getBoundingClientRect().left, from)) say('not on the line', e);
            }
            // The letters of the title count, not the box around them.
            for (const e of seen('#right h2')) {
              const letters = document.createRange();
              letters.selectNodeContents(e.querySelector('button') ?? e);
              if (!near(letters.getBoundingClientRect().left, from)) say('title off the line', e);
            }
            // The lines between hints end as far from the edge on the right as on the left.
            for (const e of seen('#right .heed')) {
              const [all, one] = [e.getBoundingClientRect(), e.firstElementChild!.getBoundingClientRect()];
              if (!near(one.left - all.left, all.right - one.right)) say('uneven inside', e);
            }
            // Buttons fill their line, so the last one of every line ends on the other side.
            if (!pane.matches('.narrow *'))
              for (const row of seen('#right .do .buttons')) {
                const all = [...row.children].map((c) => c.getBoundingClientRect());
                if (all.some((b) => !all.some((o) => near(o.top, b.top) && near(o.left, from)) || !all.some((o) => near(o.top, b.top) && near(o.right, to)))) say('buttons leave a gap', row);
              }
            // Only the text in the middle may be longer than its room, and then it fades out. The list stays in sight.
            if (pane.matches('.narrow *')) {
              const row = document.querySelector('.rows > :is(.line, .entry)');
              if (row && row.getBoundingClientRect().bottom > box.top) say('hides the list', pane);
            }
            if (pane.matches('.narrow *') && !long)
              for (const e of [pane, ...pane.querySelectorAll('*')]) if (!e.matches('#right > .body') && (/auto|scroll/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight + 1)) say(`cut off, ${e.clientHeight} of ${e.scrollHeight}`, e);
          }
          return out;
        }, LONG.includes(name));
        expect.soft([...new Set(bad)], `${language} ${size.width}`).toEqual([]);
      }
    }
  });

test('a note has the highlight color, also when that is changed', async ({ page }) => {
  const { fixture, go } = STATES['preview']!;
  for (const color of ['night', 'green'] as const) {
    await open(page, { programs, ...fixture, settings: { color } });
    await go!(page);
    const [note, tone] = await page.locator('#right .notice').first().evaluate((e) => {
      const probe = document.body.appendChild(document.createElement('i'));
      probe.style.background = 'var(--hover)';
      return [getComputedStyle(e).backgroundColor, getComputedStyle(probe).backgroundColor];
    });
    expect(note).toBe(tone);
  }
});

for (const [kind, title] of [['install', 'Alpha is installed'], ['update', 'Alpha is up to date'], ['remove', 'Alpha is gone']] as const)
  test(`the result names a single app, nothing repeats it: ${kind}`, async ({ page }) => {
    await open(page, { programs, settings: { language: 'en' }, run: sampleRun({ kind, phase: 'done', current: null, items: [runItem('Alpha', { state: 'done' })] }) });
    await expect(page.locator('#right h2')).toHaveText(title);
    await expect(page.locator('#right .run')).toHaveCount(0);
  });

test('a single app that failed still says why', async ({ page }) => {
  await open(page, { programs, settings: { language: 'en' }, run: sampleRun({ kind: 'install', phase: 'done', current: null, items: [runItem('Alpha', { state: 'failed', note: 'offline' })] }) });
  await expect(page.locator('#right h2')).toHaveText('Nothing installed');
  await expect(page.locator('#right .run')).toContainText('The download did not get through.');
});

test('the panel is as high as what it says', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await open(page, { programs, ...STATES['installed']!.fixture });
  const panel = (await page.locator('#right').boundingBox())!;
  expect(panel.height).toBeLessThan(90);
  // The way out stands beside the title.
  const [title, back] = [(await page.locator('#right h2').boundingBox())!, (await page.locator('#right .back').boundingBox())!];
  expect(Math.abs(title.y + title.height / 2 - back.y - back.height / 2)).toBeLessThan(6);
  // The list gives away no more room than the panel needs.
  await page.locator('.rows').evaluate((e) => (e.scrollTop = e.scrollHeight));
  const last = (await page.locator('.rows .line').last().boundingBox())!;
  expect(panel.y - last.y - last.height).toBeLessThan(40);
});

test('the switch for the columns is small, ends on the line and glides', async ({ page }) => {
  for (const language of ['de', 'en', 'fr', 'it'] as const) {
    await open(page, { programs, settings: { language } });
    const [all, own] = [(await page.locator('.bar .button').boundingBox())!, (await page.locator('.switch').boundingBox())!];
    expect(own.x + own.width).toBeCloseTo(all.x + all.width, 0);
    expect(own.width).toBeLessThan(all.width);
    expect(own.height).toBeLessThan(all.height);
  }
  const text = page.locator('.rows .line').first().locator('> :nth-child(3) > *');
  const x = async () => (await text.boundingBox())!.x;
  const from = await x();
  // Clicked in the page itself. From outside, a slow PC starts to look when it is over.
  const way = await page.locator('.switch [role=radio]').last().evaluate(async (button: HTMLElement) => {
    const e = document.querySelector('.rows .line > :nth-child(3) > *')!;
    const out: number[] = [];
    button.click();
    for (let i = 0; i < 40; i++) {
      await new Promise(requestAnimationFrame);
      out.push(e.getBoundingClientRect().x);
    }
    return out;
  });
  const to = await x();
  expect(to).toBeGreaterThan(from + 5);
  expect(way.filter((v) => v > from + 1 && v < to - 1).length).toBeGreaterThan(3);
});

test('no scroll bar until somebody scrolls, then it can be dragged and closes nothing', async ({ page }) => {
  await open(page, { programs, ...STATES['installed']!.fixture });
  const grip = page.locator('#grip');
  await expect(grip).toBeHidden();
  await page.locator('.rows').hover();
  await page.mouse.wheel(0, 200);
  await expect(grip).toBeVisible();
  const { x, y, width, height } = (await grip.boundingBox())!;
  await page.mouse.move(x + width / 2, y + height / 2);
  await page.mouse.down();
  await page.mouse.move(x + width / 2, y + height / 2 + 120);
  await page.mouse.up();
  expect(await page.locator('.rows').evaluate((e) => e.scrollTop)).toBeGreaterThan(800);
  await expect(page.locator('#right h2')).toHaveText('Alpha ist installiert');
  await page.mouse.move(300, 300);
  await expect(grip).toBeHidden({ timeout: 3000 });
});

test('the explanation can be closed for good and comes back when asked', async ({ page }) => {
  await open(page, { catalog, settings: { language: 'en' } });
  await page.getByRole('button', { name: 'Install apps' }).click();
  await expect(page.locator('#right')).toContainText('How it works');
  await page.getByRole('button', { name: 'Hide this explanation' }).click();
  await expect(page.locator('#right')).not.toContainText('How it works');
  expect(await savedValue(page, 'installHelp')).toBe(false);
  // Nor does it come back as soon as something is chosen.
  await page.locator('.tiles').getByRole('checkbox', { name: 'VLC' }).click();
  await expect(page.locator('#right')).not.toContainText('How it works');
  await page.locator('.tiles').getByRole('checkbox', { name: 'VLC' }).click();
  await page.getByRole('button', { name: 'How does this work?' }).click();
  await expect(page.locator('#right')).toContainText('How it works');
  expect((await calls(page)).filter((c) => c === 'set installHelp')).toHaveLength(2);
});

test('a collection lists what comes, and apart from it what is there', async ({ page }) => {
  await open(page, { catalog, settings: { language: 'en' } });
  await page.getByRole('button', { name: 'Install apps' }).click();
  const gaming = page.locator('.sets').getByRole('checkbox', { name: /^Gaming/ });
  await expect(gaming.locator('.names')).not.toContainText('Steam');
  await expect(gaming.locator('.names')).toContainText('Discord');
  await expect(gaming).toContainText('Already here: Steam');
  // As many pictures as names.
  await expect(gaming.locator('.marks > *')).toHaveCount(4);
  await expect(gaming.locator('.names svg')).toHaveCount(0);
});

test('a row of the driver list shows its device on the right', async ({ page }) => {
  const { fixture, go } = STATES['devices']!;
  await open(page, { ...fixture, settings: { language: 'en' } });
  await go!(page);
  // The first one with something new is open already.
  await expect(page.locator('#right h2')).toHaveText('North Wind Graphics 9000');
  await expect(page.locator('#right .button.main')).toHaveText('Open AMD');
  await page.locator('.entry', { hasText: 'Sound Chip' }).click();
  await expect(page.locator('#right h2')).toHaveText('Sound Chip');
  await expect(page.locator('#right .button')).toHaveCount(0);
  await expect(page.locator('.entry[aria-pressed="true"]')).toHaveCount(1);
});

for (const language of ['de', 'en', 'fr', 'it'] as const)
  test(`what an app does is never cut off: ${language}`, async ({ page }) => {
    // Three columns, the narrowest tiles there are.
    await page.setViewportSize({ width: 1270, height: 780 });
    const { fixture, go } = STATES['market']!;
    await open(page, { programs, ...fixture, settings: { ...fixture?.settings, language } });
    await go!(page);
    const cut = await page.locator('.tile .small').evaluateAll((all) => all.filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent));
    expect(cut).toEqual([]);
    // Picture, name and sign of neighbours stand at one height, however long the text is.
    const uneven = await page.locator('.tile').evaluateAll((all) => {
      const rows = new Map<number, Set<string>>();
      for (const e of all) {
        const top = Math.round(e.getBoundingClientRect().top);
        const parts = [e.firstElementChild!, e.querySelector('b')!, e.lastElementChild!].map((x) => Math.round(x.getBoundingClientRect().top + x.getBoundingClientRect().height / 2 - top));
        rows.set(top, (rows.get(top) ?? new Set()).add(parts.join()));
      }
      return [...rows.values()].filter((r) => r.size > 1).map((r) => [...r]);
    });
    expect(uneven).toEqual([]);
  });

for (const width of [1240, 720])
  test(`a very long name leaves room for the rest: ${width}`, async ({ page }) => {
    await page.setViewportSize({ width, height: 700 });
    const name = 'Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.44.35211';
    await open(page, { programs, settings: { language: 'de' }, run: sampleRun({ kind: 'install', phase: 'done', items: [runItem(name, { state: 'done' })] }) });
    const title = page.locator('#right h2');
    await expect(title).toContainText('installiert');
    const lines = await title.evaluate((e) => e.getBoundingClientRect().height / parseFloat(getComputedStyle(e).lineHeight));
    expect(lines).toBeLessThanOrEqual(3.1);
    await expect(page.locator('#right')).toContainText(name);
  });
