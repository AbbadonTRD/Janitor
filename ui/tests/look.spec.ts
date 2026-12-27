import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { open, resize } from './helpers';
import { programs, STATES } from './states';

const SIZES = [{ width: 1240, height: 780 }, { width: 720, height: 600 }];

for (const [name, { fixture, go }] of Object.entries(STATES))
  test(`text fits: ${name}`, async ({ page }) => {
    for (const size of SIZES) {
      await resize(page, size.width, size.height);
      await open(page, { programs, settings: { language: 'de', color: 'custom' }, ...fixture });
      await go?.(page);
      for (const language of ['de', 'en', 'fr', 'it'] as const) {
        await page.evaluate((l) => window.__SPEAK__(l), language);
        const bad = await page.evaluate(() => {
          const out: string[] = [];
          // What shows the rest under the pointer may be cut off.
          for (const e of document.querySelectorAll<HTMLElement>('button, h1:not(.hidden), h2, .intro p, #right p, #right li, .rows .line > :last-child')) {
            const inner = [e, ...e.querySelectorAll<HTMLElement>('.clip:not([data-tip-cut])')].find((x) => x.offsetWidth && x.scrollWidth > x.clientWidth);
            if (inner && !e.closest('.picked, .picks, .titles')) out.push(`too long: ${e.textContent!.trim()}`);
          }
          // The arrow beside a title takes no room, so only its letters count.
          for (const e of document.querySelectorAll('.titles button')) {
            const letters = document.createRange();
            letters.selectNodeContents(e.firstChild!);
            if (letters.getBoundingClientRect().width > e.parentElement!.clientWidth) out.push(`too long: ${e.textContent}`);
          }
          const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          while (walk.nextNode()) {
            const parent = walk.currentNode.parentElement!;
            if (walk.currentNode.nodeValue!.trim() && parent.offsetWidth && parseFloat(getComputedStyle(parent).fontSize) < 11) out.push(`too small: ${walk.currentNode.nodeValue}`);
            // One typeface for everything, nothing leans.
            if (walk.currentNode.nodeValue!.trim() && parent.offsetWidth && getComputedStyle(parent).fontStyle !== 'normal') out.push(`leans: ${walk.currentNode.nodeValue}`);
          }
          if (document.documentElement.scrollWidth > innerWidth) out.push('page too wide');
          // Whatever has to be clicked is in view without scrolling.
          for (const e of document.querySelectorAll<HTMLElement>('.do .button, .menu button, .intro .card, .intro button, #sections button')) {
            const { left, top, right, bottom } = e.getBoundingClientRect();
            const within = e.closest('#right')?.getBoundingClientRect() ?? { left: 0, top: 0, right: innerWidth, bottom: innerHeight };
            if (left < within.left || top < within.top || right > within.right + 1 || bottom > within.bottom + 1) out.push(`out of view: ${e.textContent!.trim()}`);
          }
          return out;
        });
        expect.soft(bad, `${language} ${size.width}`).toEqual([]);
      }
    }
  });

for (const [name, { fixture, go }] of Object.entries(STATES).filter(([name]) => !name.startsWith('menu')))
  test(`focus is visible everywhere and reaches every stop: ${name}`, async ({ page }) => {
    await open(page, { programs: programs.slice(0, 8), settings: { color: 'custom' }, ...fixture });
    await go?.(page);
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    const stops = await page.evaluate(() => {
      const all = [...document.querySelectorAll<HTMLElement>('button, input, [tabindex]')].filter((e) => e.tabIndex >= 0 && !e.closest('[inert]') && e.checkVisibility());
      all.forEach((e, i) => (e.dataset.stop = String(i)));
      return all.length;
    });
    const seen = new Set<string>();
    for (let i = 0; i < stops + 5; i++) {
      await page.keyboard.press('Tab');
      const now = await page.evaluate(() => {
        const e = document.activeElement as HTMLElement;
        const { outlineStyle, outlineWidth } = getComputedStyle(e);
        return { stop: e.dataset.stop, outline: `${outlineStyle} ${outlineWidth}`, what: e.outerHTML.slice(0, 90) };
      });
      if (now.stop === undefined) continue;
      seen.add(now.stop);
      expect(now.outline, now.what).toBe('solid 2px');
    }
    const missed = await page.evaluate((all) => [...document.querySelectorAll<HTMLElement>('[data-stop]')].filter((e) => !all.includes(e.dataset.stop!)).map((e) => e.outerHTML.slice(0, 160)), [...seen]);
    expect(missed).toEqual([]);
    expect(seen.size).toBe(stops);
  });

// SHOTS=<folder> saves pictures of the most important states.
if (process.env.SHOTS)
  for (const brightness of ['dark', 'light'] as const)
    for (const size of SIZES)
      test(`pictures: ${brightness}, ${size.width}`, async ({ page }) => {
        test.setTimeout(60_000);
        await resize(page, size.width, size.height);
        for (const name of process.env.ONLY?.split(' ') ?? ['downloading', 'installed', 'nothingSaved', 'market', 'marketFound', 'preview', 'blocked', 'confirm', 'working', 'guide', 'quiet', 'stillThere', 'done', 'menu', 'menuOnMissingDrive', 'settingsInRun', 'reading', 'filters', 'updates', 'updatesFailed', 'updating', 'updated', 'installing', 'space', 'spaceConfirm', 'spaceDone', 'devices', 'devicesNotOpened', 'history', 'historyDelete', 'historyRefused', 'intro', 'introList', 'introRight', 'introUpdates', 'introSpace']) {
          const { fixture, go } = STATES[name]!;
          await open(page, { programs, ...fixture, settings: { language: 'en', brightness, ...fixture?.settings } });
          await go?.(page);
          await page.waitForTimeout(300);
          await page.screenshot({ path: join(process.env.SHOTS!, `${name}-${brightness}-${size.width}.png`) });
        }
      });
