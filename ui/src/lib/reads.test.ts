import { afterEach, expect, test, vi } from 'vitest';
import { sampleManager, samplePackage, sampleUpdate } from '../../tests/samples.ts';
import type { ManagerPackage, PackageManager, Update } from '../bridge/types.ts';

let rows: PackageManager[] = [];
let packages: (key: string) => Promise<ManagerPackage[]>;
let updates: (key: string) => Promise<Update[]>;
const asked: string[] = [];
vi.mock('../bridge/index.ts', () => ({
  bridge: {
    managers: async () => rows,
    managerPackages: (key: string) => (asked.push(key), packages(key)),
    managerUpdates: (key: string) => (asked.push(`${key}!`), updates(key)),
  },
}));
const { Managers } = await import('./managers.svelte.ts');
const { Updates } = await import('./updates.svelte.ts');
afterEach(() => void (asked.length = 0));

const on = (key: string) => sampleManager(key, { there: true, on: true });

test('those that are on are read, and one without an answer holds up nobody', async () => {
  vi.spyOn(console, 'error').mockImplementation(() => {});
  rows = [on('store'), on('npm'), sampleManager('scoop'), on('pip'), sampleManager('choco', { there: true }), on('uv'), on('cargo')];
  packages = async (key) => (key === 'pip' ? Promise.reject('slow') : [samplePackage(`${key}:cowsay`), samplePackage(`${key}:${key}`, { canGo: false })]);
  updates = async (key) => (key === 'uv' ? Promise.reject('offline') : [sampleUpdate('cowsay', { id: `${key}:cowsay`, source: key })]);
  const managers = new Managers();
  await managers.check();
  // The apps of the Store are programs like all others.
  expect(asked.toSorted()).toEqual(['cargo', 'cargo!', 'npm', 'npm!', 'pip', 'uv', 'uv!']);
  expect(managers.packages.map((p) => p.id)).toEqual(['npm:cowsay', 'uv:cowsay', 'cargo:cowsay']);
  expect(managers.updates.map((u) => u.id)).toEqual(['npm:cowsay', 'cargo:cowsay']);
  expect([managers.troubles, managers.checking]).toEqual([{ pip: 'slow', uv: 'offline' }, false]);
});

test('switched off, nothing of it is left, also if its answer comes later', async () => {
  let answer = (_: ManagerPackage[]) => {};
  rows = [on('npm')];
  packages = () => new Promise((done) => (answer = done));
  updates = async () => [sampleUpdate('cowsay', { id: 'npm:cowsay', source: 'npm' })];
  const managers = new Managers();
  const first = managers.check();
  await vi.waitFor(() => expect(asked).toEqual(['npm']));
  managers.turn('npm', false);
  answer([samplePackage('npm:cowsay')]);
  await first;
  expect([managers.packages, managers.updates, asked]).toEqual([[], [], ['npm']]);
  packages = async () => [samplePackage('npm:cowsay')];
  await managers.turn('npm', true);
  expect([managers.packages.length, managers.updates.length]).toEqual([1, 1]);
});

test('a manager that has disappeared takes its packages and updates along', async () => {
  rows = [on('npm')];
  packages = async () => [samplePackage('npm:cowsay')];
  updates = async () => [sampleUpdate('cowsay', { id: 'npm:cowsay', source: 'npm' })];
  const managers = new Managers();
  await managers.check();
  const all = new Updates(managers);
  expect(all.known.map((u) => u.id)).toEqual(['npm:cowsay']);
  rows = [sampleManager('npm', { gets: ['OpenJS.NodeJS.LTS'] })];
  await managers.check();
  expect([managers.packages, all.list]).toEqual([[], null]);
});

test('updates of pip are never chosen by themselves', () => {
  const all = new Updates({ updates: [sampleUpdate('ruff', { id: 'pip:ruff', source: 'pip' }), sampleUpdate('eslint', { id: 'npm:eslint', source: 'npm' })] });
  expect([all.known.map((u) => u.id), all.shared.map((u) => u.id), all.unknown]).toEqual([['npm:eslint'], ['pip:ruff'], []]);
});
