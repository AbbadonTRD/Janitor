// Uses Janitor the way a person does: starts it, sees its pages and clicks. Only for a PC that is thrown away afterwards.
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
const { chromium } = createRequire(resolve('ui/package.json'))('playwright-core');

export const HOME = join(process.env.ProgramFiles, 'Janitor');
export const errors = [];
mkdirSync('pictures', { recursive: true });
export const wait = (ms) => new Promise((done) => setTimeout(done, ms));
export const ps = (text) => execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', text], { encoding: 'utf8' }).trim();

/** With normal rights, as somebody would who clicks it, and with the variables that Windows has right now. */
export function start(file, says = '') {
  const name = `open${Date.now()}`;
  const quoted = (text) => `'${text.replaceAll("'", "''")}'`;
  const what = `-Execute ${quoted(file)}${says ? ` -Argument ${quoted(says)}` : ''}`;
  ps(`$a = New-ScheduledTaskAction ${what}; $p = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\\$env:USERNAME" -LogonType Interactive -RunLevel Limited; Register-ScheduledTask ${name} -Action $a -Principal $p -Force | Out-Null; Start-ScheduledTask ${name}`);
}

export async function attach(title) {
  for (let i = 0; i < 120; i++) {
    try {
      const browser = await chromium.connectOverCDP('http://127.0.0.1:9222', { timeout: 5000 });
      const page = browser.contexts().flatMap((c) => c.pages()).find((p) => p.url().includes('tauri.localhost'));
      if (page) {
        page.on('pageerror', (e) => errors.push(`${title}: ${e.message}`));
        return { browser, page };
      }
      await browser.close();
    } catch { /* not there yet */ }
    await wait(500);
  }
  throw new Error(`no window of ${title}`);
}

let shot = 0;
export const picture = (page, name) => page.screenshot({ path: `pictures/${String(++shot).padStart(2, '0')}-${name}.png`, timeout: 15000 });

/** Clicks through the setup. `check` looks at what is there before it is closed. */
export async function install(setup, check = () => {}) {
  start(setup);
  const { browser, page } = await attach('the setup');
  await page.locator('#setup:not(.still)').waitFor({ timeout: 60000 });
  await picture(page, 'setup');
  await page.locator('#setup .button.main', { hasText: /^Install$/ }).click();
  await page.locator('#setup h1', { hasText: /is installed/ }).waitFor({ timeout: 120000 });
  await wait(700);
  await picture(page, 'installed');
  check();
  await page.locator('#setup .button', { hasText: /^Close$/ }).last().click().catch(() => {});
  await browser.close().catch(() => {});
  await wait(2000);
}

/** Opens Janitor and waits for its list of programs. */
export async function open() {
  start(join(HOME, 'janitor.exe'));
  const { browser, page } = await attach('Janitor');
  await page.locator('.rows .line').first().waitFor({ timeout: 120000 });
  await wait(1500);
  const skip = page.locator('.intro button', { hasText: /Skip|Start|Close/ }).first();
  if (await skip.count()) { await picture(page, 'intro'); await skip.click(); await wait(800); }
  return { browser, page };
}
