// Installs the setup that was just built and opens every page of Janitor once, on a PC that is thrown away afterwards.
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { errors, HOME, install, open, picture, ps, wait } from './janitor.mjs';

const setup = resolve(process.argv[2]);
const { version } = JSON.parse(readFileSync('ui/package.json', 'utf8'));
const must = (what, ok) => { console.log(ok ? 'ok ' : 'BAD', what); if (!ok) errors.push(what); };

await install(setup, () => {
  must('three programs are in their folder', ['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].every((f) => existsSync(join(HOME, f))));
  const listed = ps(`(Get-ItemProperty HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | Where-Object DisplayName -eq 'Janitor').DisplayVersion`);
  must(`Windows lists version ${version}: ${listed}`, listed === version);
  for (const file of [setup, ...['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].map((f) => join(HOME, f))]) {
    const about = ps(`$v = (Get-Item '${file}').VersionInfo; $v.ProductName + ' ' + $v.ProductVersion`);
    must(`${file} says it is Janitor ${version}: ${about}`, about === `Janitor ${version}`);
  }
});

const { browser, page } = await open();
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
