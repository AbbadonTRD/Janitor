// Installs the setup that was just built and opens every page of Janitor once, on a PC that is thrown away afterwards.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
const { chromium } = createRequire(resolve('ui/package.json'))('playwright-core');

const setup = resolve(process.argv[2]);
const version = JSON.parse(execFileSync('node', ['-p', 'JSON.stringify(require("./ui/package.json").version)'], { encoding: 'utf8' }));
const home = join(process.env.ProgramFiles, 'Janitor');
const errors = [];
mkdirSync('pictures', { recursive: true });
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const ps = (text) => execFileSync('powershell', ['-NoProfile', '-NonInteractive', '-Command', text], { encoding: 'utf8' }).trim();
const must = (what, ok) => { console.log(ok ? 'ok ' : 'BAD', what); if (!ok) errors.push(what); };

/** With normal rights, as somebody would who clicks it. */
function start(file) {
  const name = `open${Date.now()}`;
  ps(`$a = New-ScheduledTaskAction -Execute '${file}'; $p = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\\$env:USERNAME" -LogonType Interactive -RunLevel Limited; Register-ScheduledTask ${name} -Action $a -Principal $p -Force | Out-Null; Start-ScheduledTask ${name}`);
}
async function attach(title) {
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
const picture = (page, name) => page.screenshot({ path: `pictures/${String(++shot).padStart(2, '0')}-${name}.png`, timeout: 15000 });

start(setup);
const first = await attach('the setup');
await first.page.locator('#setup:not(.still)').waitFor({ timeout: 60000 });
await picture(first.page, 'setup');
await first.page.locator('#setup .button.main', { hasText: /^Install$/ }).click();
await first.page.locator('#setup h1', { hasText: /is installed/ }).waitFor({ timeout: 120000 });
await wait(700);
await picture(first.page, 'installed');
must('three programs are in their folder', ['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].every((f) => existsSync(join(home, f))));
const listed = ps(`(Get-ItemProperty HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | Where-Object DisplayName -eq 'Janitor').DisplayVersion`);
must(`Windows lists version ${version}: ${listed}`, listed === version);
for (const file of [setup, ...['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].map((f) => join(home, f))]) {
  const about = ps(`$v = (Get-Item '${file}').VersionInfo; $v.ProductName + ' ' + $v.ProductVersion`);
  must(`${file} says it is Janitor ${version}: ${about}`, about === `Janitor ${version}`);
}
await first.page.locator('#setup .button', { hasText: /^Close$/ }).last().click().catch(() => {});
await first.browser.close().catch(() => {});
await wait(2000);

start(join(home, 'janitor.exe'));
const { browser, page } = await attach('Janitor');
await page.locator('.rows .line').first().waitFor({ timeout: 120000 });
await wait(1500);
const skip = page.locator('.intro button', { hasText: /Skip|Start|Close/ }).first();
if (await skip.count()) { await picture(page, 'intro'); await skip.click(); await wait(800); }
must('programs are in the list', (await page.locator('.rows .line').count()) > 3);
const pages = page.locator('#sections button');
for (let i = 0; i < await pages.count(); i++) {
  const name = (await pages.nth(i).innerText()).replace(/\s*[\d.,']+\s*$/, '').trim();
  await pages.nth(i).click();
  // Winget and the other package managers are asked now, for the first time on this PC.
  await wait(/update|package|install/i.test(name) ? 25000 : 4000);
  await picture(page, name.toLowerCase().replace(/[^a-z]+/g, '-'));
  const words = (await page.locator('body').innerText()).replace(/\s*\n\s*/g, ' | ');
  console.log(`\n== ${name}\n${words.slice(0, 1500)}`);
  must(`"${name}" shows something`, words.length > 200);
}
must('Janitor still runs', ps('@(Get-Process janitor -ErrorAction SilentlyContinue).Count') !== '0');
await browser.close().catch(() => {});
console.log(errors.length ? `\nWrong: ${errors.join('; ')}` : '\nEverything opened.');
process.exit(errors.length ? 1 : 0);
