import { expect, test, type Page } from '@playwright/test';
import { open } from './helpers';
import { programs, STATES } from './states';

const box = async (page: Page, what: string) => (await page.locator(what).first().boundingBox())!;

/** Where the letters of an element stand. */
const baseline = (page: Page, what: string) =>
  page.locator(what).first().evaluate((e) => {
    const mark = document.createElement('span');
    mark.style.cssText = 'display:inline-block;width:0;height:0';
    e.prepend(mark);
    const y = mark.getBoundingClientRect().bottom;
    mark.remove();
    return y;
  });

for (const name of ['updates', 'space', 'devices', 'history'])
  test(`the page stands on straight lines: ${name}`, async ({ page }) => {
    const { fixture, go } = STATES[name]!;
    await open(page, { programs, ...fixture });
    await go?.(page);
    expect(Math.abs((await baseline(page, '#middle h1')) - (await baseline(page, '#right h2')))).toBeLessThanOrEqual(0.5);
    const [middle, row] = [await box(page, '#middle'), await box(page, '#middle .rows > :is(.line, .entry)')];
    expect(Math.abs(row.x - middle.x - (middle.x + middle.width - row.x - row.width))).toBeLessThanOrEqual(1);
  });

test('the table stands on straight lines', async ({ page }) => {
  await open(page, { programs });
  const [middle, row, search] = [await box(page, '#middle'), await box(page, '.rows .line'), await box(page, '.search')];
  expect(Math.abs(row.x - middle.x - (middle.x + middle.width - row.x - row.width))).toBeLessThanOrEqual(1);
  expect((await box(page, '.rows .line input')).x).toBe(search.x);
  for (const i of [2, 3, 4, 5]) {
    const cells = await Promise.all(['.titles', '.rows .line'].map((line) => box(page, `${line} > :nth-child(${i})`)));
    expect(cells[0]!.x).toBeCloseTo(cells[1]!.x, 0);
  }
});
