// Works with every package manager through the installed Janitor, on a PC that is thrown away afterwards: gets the
// manager, installs, finds, updates and removes a small package, and takes the manager away again. After each step the
// manager itself is asked what is there, so nothing here only believes what Janitor says.
import { execFileSync } from 'node:child_process';
import { appendFileSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { errors, install, open, picture, ps, start, wait } from './janitor.mjs';

const [setup, part] = process.argv.slice(2);
const MINUTE = 60_000;
const HOME = process.env.USERPROFILE;
const WORK = resolve('raw');
mkdirSync(WORK, { recursive: true });

// ---- What the managers themselves say ----

let lines = 0;
/** One line with the rights and the variables of somebody who opens a terminal now. The same that Janitor has. */
async function plain(line, minutes = 6) {
  const file = join(WORK, `${++lines}`);
  writeFileSync(`${file}.cmd`, `@echo off\r\nchcp 65001 >nul\r\ncall ${line} >"${file}.txt" 2>&1\r\n>"${file}.code" echo %errorlevel%\r\n>"${file}.end" echo x\r\n`);
  start('cmd.exe', `/c "${file}.cmd"`);
  for (const until = Date.now() + minutes * MINUTE; !existsSync(`${file}.end`); await wait(250)) {
    if (Date.now() > until) throw new Error(`"${line}" takes longer than ${minutes} minutes`);
  }
  const [out, code] = [readFileSync(`${file}.txt`, 'utf8').replaceAll('\0', ''), Number(readFileSync(`${file}.code`, 'utf8'))];
  console.log(`      > ${line}  [${code}] ${out.trim().split(/\r?\n/).slice(-2).join(' | ').slice(0, 200)}`);
  return { out, code };
}
const ok = async (line, minutes) => {
  const { out, code } = await plain(line, minutes);
  if (code !== 0) throw new Error(`the manager itself fails with ${code}: ${out.trim().slice(-400)}`);
  return out;
};
const strong = (line) => execFileSync('cmd.exe', ['/d', '/s', '/c', `"${line}"`], { encoding: 'utf8', windowsVerbatimArguments: true });
const found = (regex) => (out) => out.match(regex)?.[1] ?? null;
/** Some say more before or after it, for example that there is a newer npm. */
const inJson = (at) => (out) => {
  const all = out.match(/^[[{][\s\S]*^[\]}]/m)?.[0];
  return all ? (at(JSON.parse(all)) ?? null) : null;
};
const linux = (line) => `wsl.exe -d Ubuntu -u root -e ${line}`;
const BREW = '/home/linuxbrew/.linuxbrew/bin/brew';
const SCOOP = join(HOME, 'scoop');

/**
 * `key` is the row of the manager, `id` the package, `chip` where it stands in a search and `from` which manager of
 * several gets it, and `row` is its name in the list if that is a longer one. `asks` and `says` are how the manager tells the version, `seed` brings an old one, `tidy` takes it
 * away where the next manager uses the same package, and `why` helps to understand what went wrong.
 */
const TRIALS = [
  {
    part: 'node', key: 'npm', id: 'npm:cowsay', chip: /^npm/, from: 'npm',
    asks: 'npm ls -g --json --depth=0', says: inJson((j) => j.dependencies?.cowsay?.version),
    seed: () => ok('npm install -g cowsay@1.5.0'), tidy: 'npm uninstall -g cowsay',
  },
  {
    part: 'node', key: 'pnpm', id: 'pnpm:cowsay', chip: /^npm/, from: 'pnpm', brings: 'pnpm',
    asks: 'pnpm ls -g --json --depth=0', says: inJson((j) => j[0]?.dependencies?.cowsay?.version),
    // Without its own folder it installs nothing for the whole PC. Janitor does this by itself.
    seed: async () => {
      await ok('pnpm setup');
      await ok('pnpm add -g cowsay@1.5.0');
    },
    tidy: 'pnpm remove -g cowsay',
  },
  {
    part: 'node', key: 'bun', id: 'bun:cowsay', chip: /^npm/, from: 'Bun', brings: 'bun',
    asks: 'bun pm ls -g', says: found(/cowsay@(\d[\w.-]*)/),
    seed: () => ok('bun add -g cowsay@1.5.0'), tidy: 'bun remove -g cowsay',
  },
  {
    part: 'python', key: 'pip', id: 'pip:cowsay', chip: /^(pip|uv)/, from: 'pip',
    asks: 'python -m pip show cowsay', says: found(/^Version: (\S+)/m),
    seed: () => ok('python -m pip install --disable-pip-version-check cowsay==5.0'),
  },
  {
    part: 'python', key: 'uv', id: 'uv:pycowsay', chip: /^(pip|uv)/, from: 'uv', brings: 'uv',
    asks: 'uv tool list', says: found(/^pycowsay v(\S+)/m),
    // Whoever names a version keeps it, and Janitor offers no other. An old one from before looks like this.
    seed: async () => {
      await ok('uv tool install pycowsay==0.0.0.1');
      const receipt = join((await ok('uv tool dir')).trim(), 'pycowsay', 'uv-receipt.toml');
      writeFileSync(receipt, readFileSync(receipt, 'utf8').replace(/,\s*specifier = "[^"]*"/, ''));
    },
  },
  {
    part: 'build', key: 'dotnet', id: 'dotnet:dotnetsay', chip: /^\.NET/,
    asks: 'dotnet tool list -g', says: found(/^dotnetsay\s+(\S+)/m),
    seed: () => ok('dotnet tool install -g dotnetsay --version 2.1.4'), tidy: 'dotnet tool uninstall -g dotnetsay',
  },
  {
    part: 'build', key: 'powershell', id: 'ps7:PSWriteColor', chip: /^PowerShell/, from: 'PowerShell 7',
    asks: 'pwsh -NoProfile -Command "\'v=\' + (Get-InstalledPSResource PSWriteColor -ErrorAction Ignore).Version"', says: found(/^v=(\d\S*)/m),
    seed: () => ok('pwsh -NoProfile -Command "Install-PSResource PSWriteColor -Version 1.0.0 -Scope CurrentUser -TrustRepository -Quiet"'),
    tidy: 'pwsh -NoProfile -Command "Uninstall-PSResource PSWriteColor -Version * -Scope CurrentUser"',
  },
  {
    // Not the same as above: its versions are signed by two different people, and then Windows PowerShell refuses.
    part: 'build', key: 'powershell', id: 'ps5:powershell-yaml', chip: /^PowerShell/, from: 'Windows PowerShell',
    asks: 'powershell -NoProfile -Command "\'v=\' + (Get-InstalledModule powershell-yaml -ErrorAction Ignore).Version"', says: found(/^v=(\d\S*)/m),
    seed: () => ok('powershell -NoProfile -ExecutionPolicy Bypass -Command "Install-Module powershell-yaml -RequiredVersion 0.4.7 -Scope CurrentUser -Force"'),
    tidy: 'powershell -NoProfile -ExecutionPolicy Bypass -Command "Uninstall-Module powershell-yaml -AllVersions -Force"',
  },
  {
    // Signed by somebody else since then. PowerShell refuses, and Janitor has to say why.
    part: 'build', key: 'powershell', id: 'ps5:PSWriteColor', refuses: /Somebody else has signed the new version/,
    asks: 'powershell -NoProfile -Command "\'v=\' + (Get-InstalledModule PSWriteColor -ErrorAction Ignore).Version"', says: found(/^v=(\d\S*)/m),
    seed: () => ok('powershell -NoProfile -ExecutionPolicy Bypass -Command "Install-Module PSWriteColor -RequiredVersion 1.0.0 -Scope CurrentUser -Force"'),
  },
  {
    part: 'build', key: 'vcpkg', id: 'vcpkg:zlib', row: 'vcpkg:zlib:x64-windows', chip: /^vcpkg/, minutes: 14,
    asks: '"%VCPKG_INSTALLATION_ROOT%\\vcpkg.exe" list', says: found(/^zlib:\S+\s+(\S+)/m),
  },
  {
    part: 'build', key: 'cargo', id: 'cargo:hexyl', chip: /^Cargo/, minutes: 12,
    asks: 'cargo install --list', says: found(/^hexyl v([^:\s]+)/m),
    seed: () => ok('cargo install hexyl --version 0.14.0 --locked', 12),
  },
  {
    // Its programs stand among all others, so removing one goes another way.
    part: 'windows', key: 'winget', id: 'junegunn.fzf', chip: /^winget/, only: 'renew',
    asks: 'winget list --id junegunn.fzf --exact --accept-source-agreements --disable-interactivity', says: found(/junegunn\.fzf\s+(\d\S*)/),
    seed: () => ok('winget install --id junegunn.fzf --exact --version 0.75.0 --accept-source-agreements --accept-package-agreements --disable-interactivity'),
    tidy: 'winget uninstall --id junegunn.fzf --exact --disable-interactivity',
  },
  {
    part: 'windows', key: 'choco', id: 'choco:hexyl', chip: /^Chocolatey/,
    asks: 'choco list -r', says: found(/^hexyl\|(\S+)/m),
    // Only an administrator can do this without Janitor.
    seed: () => {
      const all = strong('choco search hexyl --exact --all-versions -r').match(/^hexyl\|\S+/gm);
      strong(`choco install hexyl --version ${all[1].split('|')[1]} -y -r --no-progress`);
    },
  },
  {
    part: 'windows', key: 'scoop', id: 'scoop:hexyl', chip: /^Scoop/, stays: true,
    asks: 'scoop list hexyl', says: found(/^hexyl\s+(\S+)/m),
    // As if it had been installed when its collection was older.
    seed: async () => {
      const git = `git -c safe.directory=* -C "${join(SCOOP, 'buckets', 'main')}"`;
      const before = (await ok(`${git} log -2 --format=%%%%H -- bucket/hexyl.json`)).trim().split(/\s+/)[1];
      if (!before) throw new Error('this collection has no history');
      await ok(`${git} checkout -q ${before} -- bucket/hexyl.json`);
      await ok('scoop install hexyl');
      await ok(`${git} checkout -q HEAD -- bucket/hexyl.json`);
    },
    tidy: 'scoop uninstall hexyl',
    why: ['dir "%USERPROFILE%\\scoop\\apps\\hexyl\\current\\"'],
  },
  {
    part: 'windows', key: 'store', id: 'store:9P7KNL5RWT25', words: 'sysinternals', chip: /^Microsoft Store/, only: 'install', program: 'Sysinternals Suite',
    asks: 'powershell -NoProfile -Command "\'v=\' + (Get-AppxPackage *Sysinternals*).Version"', says: found(/^v=(\d\S*)/m),
    why: [
      'powershell -NoProfile -Command "Get-AppxPackage *Sysinternals* | Format-List Name, Version, Status, PackageFamilyName, SignatureKind"',
      'winget list --id 9P7KNL5RWT25 --exact --source msstore --accept-source-agreements --disable-interactivity',
      'winget list Sysinternals --accept-source-agreements --disable-interactivity',
      'winget install --id 9P7KNL5RWT25 --exact --source msstore --silent --disable-interactivity --accept-source-agreements --accept-package-agreements',
    ],
  },
  {
    part: 'linux', key: 'apt', id: 'apt:cowsay', chip: /^APT/, minutes: 15,
    asks: linux('dpkg -s cowsay'), says: (out) => (/^Status: .* installed$/m.test(out) ? found(/^Version: (\S+)/m)(out) : null),
    // A new Linux is never up to date, so there is an old package already.
    old: { id: /^apt:(tzdata|libc-bin|openssl|curl|vim-tiny|tar|gzip|sed|python3-\S+|lib\S+)$/, asks: (name) => linux(`dpkg -s ${name}`), says: found(/^Version: (\S+)/m) },
  },
  {
    part: 'linux', key: 'snap', id: 'snap:hello-world', chip: /^Snap/, minutes: 10,
    asks: linux('snap list'), says: found(/^hello-world\s+(\S+)/m),
    old: { id: /^snap:go$/, asks: () => linux('snap list'), says: found(/^go\s+(\S+)/m) },
    seed: async () => {
      await ok(linux('snap install go --classic --channel=1.24/stable'), 10);
      await ok(linux('snap switch go --channel=latest/stable'));
    },
  },
  {
    part: 'linux', key: 'brew', id: 'brew:hello', chip: /^Homebrew/, minutes: 12,
    asks: `wsl.exe -d Ubuntu -e ${BREW} list --versions hello`, says: found(/^hello (\S+)/m),
    // Homebrew has no old versions. A folder with another number is all it goes by.
    seed: async () => {
      await ok(`wsl.exe -d Ubuntu -e ${BREW} install hello`, 10);
      const cellar = '/home/linuxbrew/.linuxbrew/Cellar/hello';
      await ok(`wsl.exe -d Ubuntu -e sh -c "${BREW} unlink hello && mv ${cellar}/* ${cellar}/2.0 && ${BREW} link hello"`);
    },
    // It wants somebody who is not the administrator of the Linux, and Janitor does not bring it.
    before: async () => {
      const script = join(WORK, 'brew.sh');
      writeFileSync(script, `set -e
id tester >/dev/null 2>&1 || useradd -m -s /bin/bash tester
echo 'tester ALL=(ALL) NOPASSWD:ALL' >/etc/sudoers.d/tester
apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -y -q build-essential curl git procps file
curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh -o /tmp/brew.sh
su - tester -c 'NONINTERACTIVE=1 bash /tmp/brew.sh'
printf '[boot]\\nsystemd=true\\n[user]\\ndefault=tester\\n' >/etc/wsl.conf
`.replaceAll('\r', ''));
      const inside = `/mnt/${script[0].toLowerCase()}${script.slice(2).replaceAll('\\', '/')}`;
      await ok(linux(`bash ${inside}`), 15);
      await ok('wsl.exe --terminate Ubuntu');
    },
  },
];

// ---- What a person clicks ----

const results = [];
let page;
const right = () => page.locator('#right');
const main = () => right().locator('.button.main');
const flat = (text) => text.replace(/\s*\n\s*/g, ' | ').trim();
const said = async () => flat(await right().innerText().catch(() => '')).slice(0, 700);
const tauri = (command, args) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [command, args]);
const go = (name) => page.locator('#sections button', { hasText: name }).first().click();
const css = (id) => `[data-id="${id}"]`;
const row = (key) => page.locator(`.manager[data-key="${key}"]`);
const rowSays = async (key) => flat(await row(key).locator('.num').innerText());

async function until(what, look, seconds = 60) {
  for (const end = Date.now() + seconds * 1000; ; await wait(400)) {
    const seen = await look().catch(() => null);
    if (seen) return seen;
    if (Date.now() > end) throw new Error(`${what}, waited ${seconds} s. Janitor says: ${await said()}`);
  }
}

/** Janitor asks all managers again, as with its button, and has an answer of each. */
async function lookAgain() {
  await go(/^Package managers/);
  const again = page.locator('.head .button', { hasText: 'Check again' });
  const idle = async () => {
    const quiet = async () => (await again.getAttribute('aria-disabled')) === null;
    if (!(await quiet())) return false;
    await wait(1200);
    return quiet();
  };
  await until('Janitor is still asking', idle, 400);
  await again.click();
  await until('Janitor is still asking', idle, 400);
}

const seen = new Set();
/** Clicks, and follows what Janitor does until it is over. `before` still sees what it says at the end. */
async function run(click, minutes = 8, before = async () => {}) {
  const last = await tauri('current_run').catch(() => null);
  if (last) seen.add(last.id);
  await click();
  let now = await until('nothing begins', async () => {
    const one = await tauri('current_run');
    return one && !seen.has(one.id) ? one : null;
  }, 90);
  seen.add(now.id);
  const end = Date.now() + minutes * MINUTE;
  let late = false, shown = '';
  while (!['done', 'denied', 'nothingSaved'].includes(now.phase)) {
    const state = `${now.phase}: ${now.items.map((i) => `${i.id} ${i.state}${i.note ? ` (${i.note})` : ''}`).join(', ')}`;
    if (state !== shown) console.log(`      ${(shown = state)}`);
    if (now.phase === 'askNoPoint') await right().locator('.button', { hasText: 'Go on' }).click().catch(() => {});
    if (now.items.some((i) => i.state === 'stillThere')) await right().locator('.button', { hasText: /^Skip$/ }).click().catch(() => {});
    if (Date.now() > end && !late) {
      late = true;
      await tauri('answer', { answer: 'endAndGoOn' }).catch((e) => console.log('      answer:', String(e)));
    } else if (Date.now() > end + 3 * MINUTE) throw new Error(`does not end: ${await said()}`);
    await wait(500);
    now = (await tauri('current_run').catch(() => null)) ?? now;
  }
  await wait(1500);
  const words = await said();
  console.log(`      Janitor: ${words}`);
  // After a removal Janitor first looks for what was left behind.
  await until('there is no way back', async () => (await right().locator('.back').count()) > 0, 60);
  await before();
  await right().locator('.back').first().click();
  const bad = now.items.filter((i) => !['done', 'restart'].includes(i.state));
  if (now.phase !== 'done' || bad.length) {
    throw new Error(`${late ? `ended after ${minutes} minutes, ` : ''}${now.phase} ${now.items.map((i) => `${i.id} ${i.state} ${i.note ?? ''}`).join(', ')}. Janitor says: ${words}`);
  }
  return now;
}

/** The step of one manager. What goes wrong is written down, and the next one still has its turn. */
async function step(trial, name, work) {
  const from = Date.now();
  const one = { manager: trial.id.includes(':') ? trial.id.split(':')[0] : trial.key, step: name, verdict: 'ok', about: '' };
  console.log(`\n== ${one.manager}: ${name}`);
  try {
    one.about = (await work()) ?? '';
  } catch (e) {
    one.verdict = 'FAIL';
    one.about = e.message;
    for (const line of trial.why ?? []) {
      const { out, code } = await plain(line).catch((e) => ({ out: e.message, code: -1 }));
      console.log(`      why? ${line} [${code}]\n${out.trim()}`);
    }
    await picture(page, `${one.manager}-${name.replace(/\W+/g, '-')}`).catch(() => {});
  }
  one.seconds = Math.round((Date.now() - from) / 1000);
  console.log(`   ${one.verdict} after ${one.seconds} s: ${one.about}`);
  results.push(one);
  writeFileSync('results.json', JSON.stringify(results, null, 1));
  return one.verdict === 'ok';
}

const truth = async (t) => t.says((await plain(t.asks)).out);
const must = (right, what) => { if (!right) throw new Error(what); };

/** The manager is on the PC and switched on, with the button that a person has for it. */
async function get(t) {
  await go(/^Package managers/);
  await until('there is no such row', async () => (await row(t.key).count()) > 0);
  const was = await rowSays(t.key);
  await row(t.key).locator('.choose').click();
  await wait(1500);
  const missing = /Not installed|No Linux/.test(was);
  if (missing) {
    const button = flat(await main().first().innerText());
    await run(() => main().first().click(), 15);
    await go(/^Package managers/);
    await until(`"${button}" did not bring it`, async () => !/Not installed|No Linux|Installing/.test(await rowSays(t.key)), 60);
  } else if (/^Off/.test(was)) {
    await main().first().click();
    // Chocolatey asks once more.
    if (t.key === 'choco') await main().first().click();
  }
  if (!missing && t.before) await t.before();
  await lookAgain();
  const now = await rowSays(t.key);
  must((t.key === 'winget' ? /^Always on/ : t.key === 'store' ? /apps?$/ : /packages?/).test(now), `the row says "${now}"`);
  return `was "${was}", now "${now}"`;
}

/** Searches for it and installs what stands there. */
async function add(t) {
  must(!(await truth(t)), 'it is here before the test');
  const name = t.id.split(':').pop();
  await go(/^Install apps/);
  const clear = right().locator('.button', { hasText: 'Clear selection' });
  if (await clear.count()) await clear.click();
  const box = page.getByRole('searchbox').first();
  await box.fill('');
  await box.fill(t.words ?? name);
  const chip = page.locator('.filters button', { hasText: t.chip });
  await until('there is no such place in the search', async () => (await chip.count()) > 0, 30);
  await chip.first().click();
  // Those that belong together share one tile, with the id of the first.
  const it = t.id === name ? css(name) : `[data-id$=":${name}"]`;
  const tiles = page.locator(`button.tile${it}`);
  await until(`the search does not find it: ${flat(await page.locator('.market .rows').innerText()).slice(0, 300)}`, async () => (await tiles.count()) > 0, 90);
  await tiles.first().click();
  const places = right().getByRole('radio');
  if (t.from && (await places.count())) await places.filter({ hasText: new RegExp(`^${t.from}$`) }).click();
  await until('it is not chosen', async () => (await page.locator(`button.tile.chosen${it}`).count()) > 0, 10);
  const { items } = await run(() => main().first().click(), t.minutes);
  must(items.length === 1 && items[0].id === t.id, `it installed ${items.map((i) => i.id).join()}`);
  const version = await truth(t);
  must(version, 'Janitor says it is installed, but the manager does not have it');
  if (t.program) {
    await go(/^All programs/);
    await until('it is not among the programs', async () => (await page.locator('.rows .line', { hasText: t.program }).count()) > 0, 90);
  }
  return `${version} is installed`;
}

/** The list of Janitor and the manager agree on the version. */
async function listed(t, version) {
  await go(/^Packages/);
  const line = page.locator(`.rows .line${css(t.row ?? t.id)}`);
  await until('it is not in the list', async () => (await line.count()) > 0, 30);
  // A line outside of the window has no text that is drawn.
  const shown = (await line.locator('.num').textContent()).trim();
  must(shown === version, `the list says ${shown}, the manager says ${version}`);
  return line;
}

async function remove(t) {
  const version = await truth(t);
  must(version, 'it is not here, so there is nothing to remove');
  await lookAgain();
  const line = await listed(t, version);
  await line.locator('input').click();
  await run(() => main().first().click(), t.minutes);
  const left = await truth(t);
  must(!left, `Janitor says it is gone, but the manager still has ${left}`);
  await go(/^Package managers/);
  await until('the list still shows it', async () => (await page.locator(`.rows .line${css(t.row ?? t.id)}`).count()) === 0, 90);
  return `${version} is gone`;
}

async function update(t) {
  if (t.seed) await t.seed();
  const of = t.old ? { id: null, says: t.old.says } : { id: t.id, asks: t.asks, says: t.says };
  await lookAgain();
  await go(/^Updates/);
  const offered = page.locator('.rows .line');
  await until('no such update is offered', async () => {
    const ids = await offered.evaluateAll((all) => all.map((l) => l.dataset.id));
    of.id = ids.find((id) => (t.old ? t.old.id.test(id) : id === t.id)) ?? null;
    return of.id;
  }, 90);
  of.asks ??= t.old.asks(of.id.split(':')[1]);
  const before = await truth(of);
  const line = page.locator(`.rows .line${css(of.id)}`);
  const shown = (await line.locator('.num').textContent()).trim();
  must(before && shown.startsWith(before), `Janitor offers "${shown}", the manager has ${before}`);
  const none = page.locator('.head .button', { hasText: 'Deselect all' });
  if (await none.count()) await none.click();
  if (!(await line.locator('input').isChecked())) await line.locator('input').click();
  const { items } = await run(() => main().first().click(), t.minutes);
  must(items.length === 1 && items[0].id === of.id, `it updated ${items.map((i) => i.id).join()}`);
  const after = await truth(of);
  must(after && after !== before && after === items[0].to, `it was ${before}, should be ${items[0].to} and is ${after}`);
  return `${of.id} went from ${before} to ${after}`;
}

/** Ticks everything that a program left behind and has it cleared away. */
async function clearUp() {
  await until('it does not say what is left', async () => !(await right().locator('.left').innerText()).includes('is looking'), 60);
  const boxes = right().locator('.left input[type=checkbox]');
  const count = await boxes.count();
  if (!count) return;
  for (let i = 0; i < count; i++) if (!(await boxes.nth(i).isChecked())) await boxes.nth(i).click();
  await right().locator('.button.main', { hasText: /^Clear away/ }).click();
  await until('the leftovers do not go', async () => (await right().locator('.left h3', { hasText: /cleared away$/ }).count()) > 0, 180);
  console.log(`      Janitor: ${flat(await right().locator('.left').innerText())}`);
  must(!(await right().locator('.left > ul > li').count()), 'something of it stayed');
}

/** Takes the manager itself away, the way every program goes. pnpm keeps a copy of itself among the leftovers. */
async function giveBack(t) {
  await lookAgain();
  await row(t.key).locator('.choose').click();
  const button = right().locator('.button', { hasText: /^Remove / });
  await until('there is no button to remove it', async () => (await button.count()) > 0, 30);
  await button.first().click();
  await until('the preview does not come', async () => (await main().first().getAttribute('aria-disabled')) === null, 60);
  await run(async () => {
    await main().first().click();
    await wait(500);
    const sure = right().getByRole('group').locator('.button.main');
    if (await sure.count()) await sure.click();
  }, 10, clearUp);
  await lookAgain();
  const now = await rowSays(t.key);
  must(/Not installed/.test(now), `the row still says "${now}"`);
  const { code, out } = await plain(`where ${t.brings}`);
  must(code !== 0, `Windows still finds ${out.trim()}`);
  return 'the manager is gone';
}

// ---- All of it ----

const policy = ps(`$p = Get-ItemProperty HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System; "$((Get-CimInstance Win32_OperatingSystem).Caption), EnableLUA $($p.EnableLUA), ConsentPromptBehaviorAdmin $($p.ConsentPromptBehaviorAdmin)"`);
console.log(policy);
await plain('whoami /groups | findstr /i "Label S-1-5-32-544"');
await plain('winget --version');

await install(resolve(setup));
let browser;
({ browser, page } = await open());
await go(/^Package managers/);
await until('no managers', async () => (await page.locator('.manager').count()) > 3);
for (const m of await tauri('managers')) console.log(`   ${m.key}: there ${m.there}, on ${m.on}, parts ${m.parts}, gets ${m.gets}, needs ${m.needs}`);

for (const t of TRIALS.filter((t) => t.part === part)) {
  if (t.refuses) {
    await step(t, 'say why an update is refused', async () => {
      const why = await update(t).then(() => 'it updated', (e) => e.message);
      must(t.refuses.test(why), why);
      return 'the reason is there';
    });
    continue;
  }
  if (!(await step(t, 'have the manager', () => get(t)))) continue;
  const added = await step(t, 'search and install', () => add(t));
  if (t.only === 'install') continue;
  if (added && t.only !== 'renew') await step(t, 'remove', () => remove(t));
  const tidy = () => (t.tidy ? plain(t.tidy).catch((e) => console.log(e.message)) : null);
  // What could not be removed is in the way of an old one.
  if (!added || t.only || results.at(-1).verdict !== 'ok') await tidy();
  if (t.seed || t.old) await step(t, 'find and make an update', () => update(t));
  await tidy();
  if (t.brings) await step(t, 'remove the manager', () => giveBack(t));
}
await picture(page, 'end').catch(() => {});
await browser.close().catch(() => {});
const log = join(process.env.LOCALAPPDATA, 'Janitor', 'helper.log');
if (existsSync(log)) copyFileSync(log, 'helper.log');

const table = ['| Manager | Step | Result | Seconds | |', '|---|---|---|---|---|', ...results.map((r) => `| ${r.manager} | ${r.step} | ${r.verdict} | ${r.seconds} | ${r.about.replace(/[|\r\n]+/g, ' ').slice(0, 400)} |`)].join('\n');
console.log(`\n${table}`);
if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `### ${part}, ${policy}\n\n${table}\n`);
if (errors.length) console.log(`\nErrors in the page: ${errors.join('; ')}`);
process.exit(errors.length || !results.length || results.some((r) => r.verdict !== 'ok') ? 1 : 0);
