// Installs the setup that was just built and opens every page of Janitor once, on a PC that is thrown away afterwards.
// With a second setup, that older version is there first and still open.
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { errors, HOME, install, open, picture, ps, wait } from './janitor.mjs';

const setup = resolve(process.argv[2]);
const older = process.argv[3] && resolve(process.argv[3]);
const { version } = JSON.parse(readFileSync('ui/package.json', 'utf8'));
const must = (what, ok) => { console.log(ok ? 'ok ' : 'BAD', what); if (!ok) errors.push(what); };

const versionOf = (file) => ps(`(Get-Item '${file}').VersionInfo.ProductVersion`);
const runs = () => ps('@(Get-Process janitor -ErrorAction SilentlyContinue).Count') !== '0';
// The old one stays open while the setup is, so it needs a port of its own.
const port = older ? 9223 : 9222;
if (older) {
  ps(`Set-ItemProperty HKLM:\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments 'janitor.exe' '--remote-debugging-port=${port}'`);
  await install(older);
  const was = versionOf(join(HOME, 'janitor.exe'));
  must(`the older version is there: ${was}`, was !== '' && was !== version);
  const { browser, first } = await open(port);
  must('it greets somebody new', first);
  await browser.close().catch(() => {});
  must('it is still open', runs());
}

await install(setup, () => {
  must('three programs are in their folder', ['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].every((f) => existsSync(join(HOME, f))));
  const listed = ps(`(Get-ItemProperty HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* | Where-Object DisplayName -eq 'Janitor').DisplayVersion`);
  must(`Windows lists version ${version}: ${listed}`, listed === version);
  for (const file of [setup, ...['janitor.exe', 'janitor-helper.exe', 'uninstall.exe'].map((f) => join(HOME, f))]) {
    const about = ps(`$v = (Get-Item '${file}').VersionInfo; $v.ProductName + ' ' + $v.ProductVersion`);
    must(`${file} says it is Janitor ${version}: ${about}`, about === `Janitor ${version}`);
  }
}, !!older);

const { browser, page, first } = await open(port);
if (older) must('it remembers that it has greeted already', !first);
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
must('Janitor still runs', runs());
await browser.close().catch(() => {});
console.log(errors.length ? `\nWrong: ${errors.join('; ')}` : '\nEverything opened.');
process.exit(errors.length ? 1 : 0);
