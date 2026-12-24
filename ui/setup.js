// Builds the installer: one file that carries the app, its helper and its remover. Installs nothing.
import { execSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { brotliCompressSync } from 'node:zlib';

const root = resolve(import.meta.dirname, '..');
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
const release = join(target, 'release');
const payload = join(target, 'payload');
// Rust writes the folders of whoever builds into the files. The last match wins, so the widest comes first.
const cargo = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
const paths = Object.entries({ [homedir()]: 'home', [cargo]: 'cargo', [target]: 'target', [root]: 'janitor' });
// In this form a folder may have spaces in its name.
const CARGO_ENCODED_RUSTFLAGS = paths.map(([from, to]) => `--remap-path-prefix=${resolve(from)}=${to}`).join('\x1f');
const run = (command, cwd, env = {}) => execSync(command, { cwd, stdio: 'inherit', env: { ...process.env, CARGO_ENCODED_RUSTFLAGS, ...env } });

/** What must not be in a file that goes to other PCs. */
function check(file) {
  const text = readFileSync(file, 'latin1');
  // Runs with administrator rights. A file of Microsoft that is not on every PC would be looked for where anybody may write.
  if (/VCRUNTIME|MSVCP/i.test(text)) throw new Error(`${file} needs the runtime of Visual C++`);
  if (text.toLowerCase().includes(homedir().toLowerCase())) throw new Error(`${file} names the folder of whoever built it`);
}

rmSync(payload, { recursive: true, force: true });
mkdirSync(payload, { recursive: true });
run('npm run build', join(root, 'ui'));
run('npx vite build --mode setup --outDir dist-setup', join(root, 'ui'));
run('npx --prefix ../ui tauri build --no-bundle', join(root, 'app'));
run('cargo build --release -p janitor-helper --bin janitor-helper', root);
// The same program without anything in it is the one that stays and removes.
run('npx --prefix ../ui tauri build --no-bundle', join(root, 'setup'), { JANITOR_PAYLOAD: '' });

const files = {
  'janitor.exe': join(release, 'janitor.exe'),
  'janitor-helper.exe': join(release, 'janitor-helper.exe'),
  'Microsoft.Management.Deployment.winmd': join(root, 'packages/winmd/Microsoft.Management.Deployment.winmd'),
  'uninstall.exe': join(release, 'janitor-setup.exe'),
};
for (const [name, from] of Object.entries(files)) {
  if (name.endsWith('.exe')) check(from);
  copyFileSync(from, join(payload, name));
  writeFileSync(join(payload, `${name}.br`), brotliCompressSync(readFileSync(from)));
}
run('npx --prefix ../ui tauri build --no-bundle', join(root, 'setup'), { JANITOR_PAYLOAD: payload });
const setup = join(release, 'Janitor Setup.exe');
copyFileSync(join(release, 'janitor-setup.exe'), setup);
check(setup);
console.log(`${setup}: ${(statSync(setup).size / 1e6).toFixed(1)} MB`);
