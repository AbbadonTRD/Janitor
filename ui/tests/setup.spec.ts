import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import type { SetupFixture } from '../src/setup/bridge.ts';
import { openSetup } from './helpers';

const made = (page: Page) => page.evaluate(() => (window.__CALLS__ as unknown[][]).filter(([name]) => name !== 'show'));
const button = (page: Page, name: string | RegExp) => page.locator('.page').getByRole('button', { name });
const title = (page: Page) => page.getByRole('heading', { level: 1 });
const own = (page: Page) => page.locator('.own').evaluate((e) => e.getBoundingClientRect().height);

const old: SetupFixture = { mode: 'update', installed: '0.0.9' };
const here: SetupFixture = { mode: 'remove', installed: '0.1.0' };

test('installs without the desktop, takes its place in the list and opens Janitor', async ({ page }) => {
  await openSetup(page);
  await expect(title(page)).toHaveText('Janitor installieren');
  await expect(page.locator('.middle h2')).toHaveText('25 Programme auf diesem PC');
  await expect.poll(() => own(page)).toBe(76);
  await button(page, 'Installieren').click();
  await expect(title(page)).toHaveText('Janitor ist installiert');
  await expect(page.locator('.page > p')).toContainText('Inkwell Notes');
  await expect(page.locator('.middle h2')).toHaveText('26 Programme auf diesem PC');
  await expect.poll(() => own(page)).toBe(41);
  await button(page, 'Janitor öffnen').click();
  expect(await made(page)).toEqual([['install', false], ['openJanitor'], ['close']]);
});

test('puts it on the desktop only if asked', async ({ page }) => {
  await openSetup(page);
  await page.getByLabel('Auch auf den Desktop legen').check();
  await button(page, 'Installieren').click();
  await expect(title(page)).toHaveText('Janitor ist installiert');
  expect(await made(page)).toEqual([['install', true]]);
});

test('says that Windows waits, and where', async ({ page }) => {
  await openSetup(page, { waits: true });
  await button(page, 'Installieren').click();
  await expect(page.locator('.steps .now')).toHaveText('Erlaubnis von Windows');
  await expect(page.getByRole('status')).toContainText('auf Ja');
  await button(page, 'Fenster zeigen').click();
  await expect(page.getByRole('status')).toContainText('Taskleiste');
  await expect(page.locator('.own .sub')).toHaveText('wartet auf dein Ja in Windows');
});

test('a No changes nothing and can be asked again', async ({ page }) => {
  await openSetup(page, { stopped: { why: 'denied' } });
  await button(page, 'Installieren').click();
  await expect(title(page)).toHaveText('Windows hat nicht zugestimmt');
  await expect.poll(() => own(page)).toBe(76);
  await button(page, 'Nochmals fragen').click();
  await expect(title(page)).toHaveText('Windows hat nicht zugestimmt');
  expect(await made(page)).toEqual([['install', false], ['install', false]]);
});

test('what Windows refused can be reported, the rest cannot', async ({ page }) => {
  await openSetup(page, { stopped: { why: 'windows', what: 'Access is denied. (os error 5)' } });
  await page.locator('.button.main').click();
  await page.getByRole('button', { name: 'Das melden' }).click();
  expect((await page.evaluate(() => window.__CALLS__)).at(-1)).toEqual(['report', 'install', 'Access is denied. (os error 5)']);
  await openSetup(page, { stopped: { why: 'open' } });
  await page.locator('.button.main').click();
  await expect(page.locator('h1')).toHaveText('Janitor ist noch offen');
  await expect(page.getByRole('button', { name: 'Das melden' })).toHaveCount(0);
});

for (const [why, says] of [['open', 'Janitor ist noch offen'], ['place', 'Der Ordner ist nicht geschützt'], ['windows', 'Das hat nicht geklappt']] as const)
  test(`names the reason: ${why}`, async ({ page }) => {
    await openSetup(page, { stopped: { why, what: 'os error 5' } });
    await button(page, 'Installieren').click();
    await expect(title(page)).toHaveText(says);
    await expect(page.locator('.page dd')).toHaveText('os error 5');
  });

test('closes an open Janitor first and says so before', async ({ page }) => {
  await openSetup(page, { ...old, open: true, waits: true });
  await expect(page.locator('.foot p')).toContainText('Janitor ist offen');
  await button(page, 'Aktualisieren').click();
  await expect(page.locator('.steps li')).toHaveText(['Janitor schliessen', 'Erlaubnis von Windows', 'Dateien austauschen', 'Startmenü ergänzen']);
  await expect(page.locator('.steps .ok')).toHaveText(['Janitor schliessen']);
});

test('does not count twice what is there already', async ({ page }) => {
  await openSetup(page, old);
  await expect(page.locator('.middle h2')).toHaveText('26 Programme auf diesem PC');
  await button(page, 'Aktualisieren').click();
  await expect(title(page)).toHaveText('Janitor ist aktuell');
  await expect(page.locator('.middle h2')).toHaveText('26 Programme auf diesem PC');
});

for (const [mode, says] of [['newer', 'neuere Version'], ['nothing', 'nicht installiert']] as const)
  test(`offers nothing where there is nothing to do: ${mode}`, async ({ page }) => {
    await openSetup(page, { mode, installed: mode === 'newer' ? '9.0.0' : null });
    await expect(title(page)).toContainText(says);
    await expect(page.locator('.page button')).toHaveText(['Schliessen']);
  });

test('keeps the data unless told otherwise', async ({ page }) => {
  await openSetup(page, here);
  await button(page, 'Entfernen').click();
  await expect(title(page)).toHaveText('Janitor ist entfernt');
  await expect(page.locator('.page > p')).toContainText('liegen weiter auf dem PC');
  await expect.poll(() => own(page)).toBe(0);
  await expect(page.locator('.middle h2')).toHaveText('25 Programme auf diesem PC');
  expect(await made(page)).toEqual([['remove', false]]);
});

test('says what goes with the data, and what stayed', async ({ page }) => {
  await openSetup(page, { ...here, backups: 3, kept: true });
  await expect(page.locator('.pick').last()).toContainText('Auch die 3 Sicherungen');
  await page.getByLabel(/Alles löschen/).check();
  await button(page, 'Entfernen').click();
  await expect(page.locator('.page > p')).toContainText('liess sich nicht löschen');
  expect(await made(page)).toEqual([['remove', true]]);
});

test('works with the keyboard', async ({ page }) => {
  await openSetup(page);
  await button(page, 'Installieren').focus();
  await page.keyboard.press('Enter');
  await expect(title(page)).toHaveText('Janitor ist installiert');
  await expect(title(page)).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(button(page, 'Janitor öffnen')).toBeFocused();
});

/** Every page as it looks, by name. */
const PAGES: Record<string, { fixture?: SetupFixture; go?: true }> = {
  install: {},
  open: { fixture: { ...old, open: true } },
  repair: { fixture: { mode: 'repair', installed: '0.1.0' } },
  newer: { fixture: { mode: 'newer', installed: '9.0.0' } },
  nothing: { fixture: { mode: 'nothing' } },
  remove: { fixture: { ...here, open: true, backups: 12 } },
  asks: { fixture: { ...old, open: true, waits: true }, go: true },
  denied: { fixture: { stopped: { why: 'denied' } }, go: true },
  stillOpen: { fixture: { stopped: { why: 'open' } }, go: true },
  unsafe: { fixture: { stopped: { why: 'place', what: 'C:\\Program Files\\Janitor\\janitor-helper.exe' } }, go: true },
  failed: { fixture: { ...here, stopped: { why: 'windows', what: 'Access is denied. (os error 5)' } }, go: true },
  installed: { go: true },
  removed: { fixture: { ...here, kept: true }, go: true },
};

for (const [name, { fixture, go }] of Object.entries(PAGES))
  test(`text fits: ${name}`, async ({ page }) => {
    for (const language of ['de', 'en', 'fr', 'it'] as const) {
      await openSetup(page, { ...fixture, settings: { language } });
      if (go) {
        await page.locator('.page .main').click();
        await page.locator(fixture?.waits ? '.steps' : '.page:not(:has(.steps)) .main').waitFor();
        if (!fixture?.waits) await page.waitForFunction(() => !document.querySelector('.steps'));
      }
      const bad = await page.evaluate(() => {
        const inside = document.querySelector('.page')!.getBoundingClientRect();
        const parts = [...document.querySelectorAll<HTMLElement>('.page > *, .page .button, .page li, .page dd')];
        const out = parts.filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline').map((e) => `too long: ${e.textContent}`);
        const blocks = [...document.querySelectorAll('.page > *')].map((e) => e.getBoundingClientRect());
        blocks.forEach((b, i) => {
          if (b.bottom > inside.bottom - 27 || (i && b.top < blocks[i - 1]!.bottom + 8)) out.push(`no room: block ${i}`);
        });
        return out;
      });
      expect.soft(bad, language).toEqual([]);
    }
  });

test('the row of Janitor stands on the lines of the list', async ({ page }) => {
  await openSetup(page, old);
  const left = (what: string) => page.locator(what).first().evaluate((e) => e.getBoundingClientRect().left);
  expect(await left('.own img')).toBe(await left('.line img'));
  expect(await left('.title b')).toBe(await left('.line img'));
});

if (process.env.SHOTS)
  for (const brightness of ['dark', 'light'] as const)
    for (const [name, { fixture, go }] of Object.entries(PAGES))
      test(`picture: ${brightness} ${name}`, async ({ page }) => {
        await openSetup(page, { ...fixture, settings: { brightness, ...fixture?.settings } });
        if (go) await page.locator('.page .main').click();
        await page.waitForTimeout(2600);
        await page.screenshot({ path: join(process.env.SHOTS!, `${brightness}-${name}.png`) });
      });
