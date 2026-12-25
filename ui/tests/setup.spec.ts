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

test('Janitor can be gone although something went wrong, then trying again clears up the rest', async ({ page }) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await openSetup(page, { ...here, stopped: { why: 'lost', what: 'the other side is gone' }, after: { mode: 'nothing', installed: null, sizeKb: 0 } });
  await page.locator('input[value="all"]').check();
  await button(page, 'Entfernen').click();
  await expect(title(page)).toHaveText('Das hat nicht geklappt');
  await expect(page.locator('.page > p')).toHaveText('Ein Teil von Janitor kann noch da sein. Versuch es nochmals.');
  await button(page, 'Nochmals versuchen').click();
  await expect(title(page)).toHaveText('Das hat nicht geklappt');
  expect(await made(page)).toEqual([['remove', true], ['remove', true]]);
  expect(errors).toEqual([]);
});

test('an installation that ended in the middle is not called undone', async ({ page }) => {
  await openSetup(page, { stopped: { why: 'lost', what: 'the other side is gone' } });
  await button(page, 'Installieren').click();
  await expect(page.locator('.page > p')).toHaveText('Es hat mittendrin aufgehört. Janitor kann unvollständig sein. Versuch es nochmals.');
  await button(page, 'Das melden').click();
  expect((await made(page)).at(-1)).toEqual(['report', 'install', 'the other side is gone']);
});

const refused = { why: 'windows', what: 'Access is denied. (os error 5)' } as const;
const toReport = async (page: Page, fixture: SetupFixture = {}) => {
  await openSetup(page, { stopped: refused, sends: true, ...fixture });
  await page.locator('.button.main').click();
  await page.getByRole('button', { name: 'Das melden' }).click();
  await page.locator('.page pre').waitFor();
};

test('with an address built in, the setup sends it straight to the maker', async ({ page }) => {
  await toReport(page);
  // First everything is shown, and nothing has left.
  await expect(page.locator('.page pre')).toHaveText('Janitor Setup 0.1.0\nWindows 11 25H2 (26300.1)\ninstall: Access is denied. (os error 5)');
  await expect(page.locator('.page')).toContainText('ohne deinen Namen auf GitHub, wo es jeder lesen kann');
  expect(await made(page)).toEqual([['install', false], ['reportDetails', 'install', refused.what]]);
  await page.getByRole('textbox', { name: 'Wie kann man dich erreichen? (freiwillig)' }).fill(' me@example.org ');
  await button(page, 'Senden').click();
  await expect(title(page)).toHaveText('Danke, angekommen');
  await expect(title(page)).toBeFocused();
  await expect(page.locator('.page')).toContainText('Nummer 17');
  expect((await made(page)).at(-1)).toEqual(['sendReport', 'install', refused.what, 'me@example.org']);
  await button(page, 'Schliessen').click();
  expect((await made(page)).at(-1)).toEqual(['close']);
});

test('from there it also goes to GitHub, and back', async ({ page }) => {
  await toReport(page);
  await button(page, 'Mit meinem GitHub Konto').click();
  expect((await made(page)).at(-1)).toEqual(['report', 'install', refused.what]);
  await button(page, 'Zurück').click();
  await expect(title(page)).toHaveText('Das hat nicht geklappt');
});

for (const [code, says] of [['offline', 'kommt gerade nicht durch'], ['busy', 'in einer Stunde'], ['server', 'nimmt gerade nichts an'], ['moon', 'nimmt gerade nichts an']] as const)
  test(`the setup says why a report did not arrive: ${code}`, async ({ page }) => {
    await toReport(page, { refuses: code });
    await page.getByRole('textbox').fill('me');
    await button(page, 'Senden').click();
    await expect(page.getByRole('alert')).toContainText(says);
    await expect(page.getByRole('textbox')).toHaveValue('me');
    await expect(button(page, 'Senden')).toBeVisible();
  });

test('a double click on «Das melden» does not reach GitHub, whose button comes up in the same place', async ({ page }) => {
  await openSetup(page, { stopped: refused, sends: true });
  await page.locator('.button.main').click();
  const box = (await page.getByRole('button', { name: 'Das melden' }).boundingBox())!;
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.click(x, y);
  await page.locator('.page pre').waitFor();
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.up({ clickCount: 2 });
  expect((await made(page)).map(([name]) => name)).not.toContain('report');
  await page.mouse.click(x, y);
  expect((await made(page)).at(-1)).toEqual(['report', 'install', refused.what]);
});

test('the setup sends a report only once at a time', async ({ page }) => {
  await toReport(page, { refuses: 'never' });
  await button(page, 'Senden').dblclick();
  await button(page, 'Wird gesendet').click({ force: true });
  expect((await made(page)).filter(([name]) => name === 'sendReport')).toHaveLength(1);
});

for (const [why, says] of [['open', 'Janitor ist noch offen'], ['place', 'Der Ordner ist nicht geschützt'], ['lost', 'Das hat nicht geklappt'], ['windows', 'Das hat nicht geklappt']] as const)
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

const LONG = 'Es konnte nicht geschrieben werden: C:\\Program Files\\Janitor\\Microsoft.Management.Deployment.winmd. Der Prozess kann nicht auf die Datei zugreifen, da sie von einem anderen Prozess verwendet wird. (os error 32)';
const reportIt = async (page: Page) => {
  await page.locator('.page .button').nth(1).click();
  await page.locator('.page pre').waitFor();
};

/** Every page as it looks, by name. */
const PAGES: Record<string, { fixture?: SetupFixture; go?: true; then?: (page: Page) => Promise<unknown> }> = {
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
  lost: { fixture: { stopped: { why: 'lost', what: 'failed to fill whole buffer' } }, go: true },
  failed: { fixture: { ...here, stopped: { why: 'windows', what: 'Access is denied. (os error 5)' } }, go: true },
  report: { fixture: { stopped: { why: 'windows', what: LONG }, sends: true }, go: true, then: reportIt },
  reportNotSent: {
    fixture: { stopped: { why: 'windows', what: LONG }, sends: true, refuses: 'offline' },
    go: true,
    then: async (page) => {
      await reportIt(page);
      await page.locator('.page .main').click();
      await page.getByRole('alert').waitFor();
    },
  },
  reportSent: {
    fixture: { stopped: refused, sends: true },
    go: true,
    then: async (page) => {
      await reportIt(page);
      await page.locator('.page .main').click();
      await page.locator('.page:not(:has(pre))').waitFor();
    },
  },
  installed: { go: true },
  removed: { fixture: { ...here, kept: true }, go: true },
};

for (const [name, { fixture, go, then }] of Object.entries(PAGES))
  test(`text fits: ${name}`, async ({ page }) => {
    for (const language of ['de', 'en', 'fr', 'it'] as const) {
      await openSetup(page, { ...fixture, settings: { language } });
      if (go) {
        await page.locator('.page .main').click();
        await page.locator(fixture?.waits ? '.steps' : '.page:not(:has(.steps)) .main').waitFor();
        if (!fixture?.waits) await page.waitForFunction(() => !document.querySelector('.steps'));
      }
      await then?.(page);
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
    for (const [name, { fixture, go, then }] of Object.entries(PAGES))
      test(`picture: ${brightness} ${name}`, async ({ page }) => {
        await openSetup(page, { ...fixture, settings: { brightness, ...fixture?.settings } });
        if (go) await page.locator('.page .main').click();
        await then?.(page);
        await page.waitForTimeout(2600);
        await page.screenshot({ path: join(process.env.SHOTS!, `${brightness}-${name}.png`) });
      });
