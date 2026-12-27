import { expect, test } from 'vitest';
import type { CatalogApp } from '../bridge/types.ts';
import { sampleManager } from '../../tests/samples.ts';
import { plan } from './bundle.ts';

const app = (id: string, more: Partial<CatalogApp> = {}): CatalogApp => ({ id, name: id, group: null, publisher: null, version: '1', installed: null, scope: 'user', asksOnce: false, extra: null, program: null, ...more });
const rows = [
  sampleManager('scoop', { gets: ['scoop:scoop'] }),
  sampleManager('npm', { gets: ['OpenJS.NodeJS.LTS'] }),
  sampleManager('pnpm', { gets: ['OpenJS.NodeJS.LTS', 'pnpm.pnpm'] }),
  sampleManager('cargo', { there: true }),
  sampleManager('vcpkg'),
  sampleManager('brew', { gets: ['wsl:Ubuntu'], needs: 'linux' }),
];
const none = new Set<string>();

test('a missing package manager comes first, and each thing only once', () => {
  const { ids, along } = plan([app('Git.Git'), app('npm:cowsay'), app('scoop:hexyl'), app('pnpm:tsx')], none, rows);
  expect(ids).toEqual(['OpenJS.NodeJS.LTS', 'scoop:scoop', 'pnpm.pnpm', 'Git.Git', 'npm:cowsay', 'scoop:hexyl', 'pnpm:tsx']);
  expect(along).toEqual([{ name: 'npm', asks: true }, { name: 'Scoop', asks: false }, { name: 'pnpm', asks: true }]);
  // Whoever gets something bigger along has to know.
  expect(plan([app('pnpm:tsx')], none, rows).along.map((a) => a.name)).toEqual(['Node.js', 'pnpm']);
});

test('the Node.js of the list itself is enough, and it comes before what needs it', () => {
  const { ids, along } = plan([app('npm:cowsay'), app('Git.Git'), app('OpenJS.NodeJS')], none, rows);
  expect([ids, along]).toEqual([['OpenJS.NodeJS', 'npm:cowsay', 'Git.Git'], []]);
  // Without it, Janitor gets its own.
  expect(plan([app('npm:cowsay'), app('OpenJS.NodeJS')], new Set(['OpenJS.NodeJS']), rows).ids).toEqual(['OpenJS.NodeJS.LTS', 'npm:cowsay']);
});

test('says for each app what happens with it', () => {
  const all = [app('a', { installed: '1' }), app('b'), app('c'), app('brew:wget'), app('vcpkg:zlib'), app('cargo:rg')];
  const { entries, ids, along } = plan(all, new Set(['c']), rows);
  expect(entries.map((e) => e.state)).toEqual(['here', 'comes', 'out', 'needs', 'needs', 'comes']);
  expect(entries.map((e) => e.needs)).toEqual([null, null, null, 'Linux', 'vcpkg', null]);
  expect([ids, along]).toEqual([['b', 'cargo:rg'], []]);
});

test('only a page to visit is nothing to install', () => {
  const extra = { page: 'https://github.com/a/b', can: false, needs: [], window: false, commands: [] };
  expect(plan([app('skill:x', { extra })], none, rows).entries[0]!.state).toBe('page');
});

const skill = (needs: string[], commands = ['claude plugin install x']) => app('skill:x', { extra: { page: 'https://github.com/a/b', can: false, needs, window: false, commands } });

test('a skill brings what this PC lacks for it, or takes what the list has', () => {
  const both = ['Anthropic.ClaudeCode', 'Git.Git'];
  const { entries, ids, along } = plan([skill(both), app('Git.Git')], none, rows);
  expect(entries[0]!.state).toBe('comes');
  expect(ids).toEqual(['Git.Git', 'Anthropic.ClaudeCode', 'skill:x']);
  expect(along).toEqual([{ name: 'Claude Code', asks: true }]);
  // One Node.js is enough for all of them.
  expect(plan([skill(['OpenJS.NodeJS.LTS']), app('npm:cowsay')], none, rows).ids).toEqual(['OpenJS.NodeJS.LTS', 'skill:x', 'npm:cowsay']);
  expect(plan([skill([], [])], none, rows).entries[0]!.state).toBe('page');
});

test('what is being changed already is neither started again nor brought along', () => {
  const { entries, ids, along } = plan([app('Git.Git'), app('scoop:hexyl')], none, rows, new Set(['Git.Git', 'scoop:scoop']));
  expect(entries.map((e) => e.state)).toEqual(['taken', 'comes']);
  expect([ids, along]).toEqual([['scoop:hexyl'], []]);
});

test('names the package managers that have to be switched on for it', () => {
  const some = [...rows, sampleManager('choco', { there: true }), sampleManager('uv', { there: true, on: true })];
  expect(plan([app('uv:ruff'), app('choco:foo'), app('scoop:hexyl')], none, some).turns).toEqual(['scoop', 'choco']);
  expect(plan([app('choco:foo')], new Set(['choco:foo']), some).turns).toEqual([]);
});
