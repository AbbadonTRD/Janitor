import { expect, test } from 'vitest';
import { sampleHit, sampleManager, samplePackage } from '../../tests/samples.ts';
import { join, offers, packageHere, places, same, withOthers } from './places.ts';

const on = (key: string, parts = [key]) => sampleManager(key, { there: true, on: true, parts });
const nothing = () => undefined;

test('those with the same registry are asked once, and each of them can install it', () => {
  const all = places([on('store'), sampleManager('npm', { there: true }), on('pnpm'), on('bun'), on('pip'), on('uv'), on('powershell', ['ps5', 'ps7']), sampleManager('scoop')]);
  expect(all).toEqual([
    { key: 'store', parts: ['store'] },
    { key: 'pnpm', parts: ['pnpm', 'bun'] },
    // Tools of uv do not disturb each other, so it comes first.
    { key: 'uv', parts: ['uv', 'pip'] },
    { key: 'powershell', parts: ['ps7', 'ps5'] },
  ]);
  const [first] = offers(all[1]!, [sampleHit('pnpm:cowsay')], nothing);
  expect([first!.id, first!.others!.map((o) => o.id)]).toEqual(['pnpm:cowsay', ['bun:cowsay']]);
  // Whatever answered, the first one of them is suggested.
  expect(offers(all[3]!, [sampleHit('ps5:Pester')], nothing)[0]!.id).toBe('ps7:Pester');
});

test('what one of them has is there already', () => {
  const [npm] = places([on('npm'), on('pnpm')]);
  const [it] = offers(npm!, [sampleHit('npm:cowsay')], packageHere([samplePackage('pnpm:Cowsay', { version: '3' })]));
  // Only by the name it has here it can be removed.
  expect([it!.id, it!.installed]).toEqual(['pnpm:Cowsay', '3']);
  const here = packageHere([samplePackage('pip:Ruamel_Yaml'), samplePackage('npm:foo.js')]);
  // To pip these are the same name, to npm they are not.
  expect([here('pip:ruamel.yaml')?.version, here('npm:foo-js'), here('uv:ruamel.yaml')]).toEqual(['1.0.0', undefined, undefined]);
});

test('only the same name in a collection of apps is the same app', () => {
  const app = { ...offers({ key: 'x', parts: ['x'] }, [sampleHit('x:y')], nothing)[0]!, id: 'Git.Git', name: 'Git', hit: undefined };
  const found = {
    scoop: offers({ key: 'scoop', parts: ['scoop'] }, [sampleHit('scoop:git'), sampleHit('scoop:git-lfs')], nothing),
    npm: offers({ key: 'npm', parts: ['npm'] }, [sampleHit('npm:git')], nothing),
  };
  expect(withOthers(app, found).others!.map((o) => o.id)).toEqual(['scoop:git']);
  // Something nobody can choose has no second place either.
  expect(withOthers({ ...app, installed: '1' }, found).others).toBeUndefined();
});

test('a choice of places keeps its order', () => {
  const [it] = offers({ key: 'npm', parts: ['npm', 'pnpm', 'bun'] }, [sampleHit('npm:cowsay')], nothing);
  const bun = it!.others!.find((o) => o.id === 'bun:cowsay')!;
  const moved = join(it!, bun);
  expect([moved.id, moved.others!.map((o) => o.id)]).toEqual(['bun:cowsay', ['npm:cowsay', 'pnpm:cowsay']]);
  expect(join(moved, moved.others![0]!).id).toBe('npm:cowsay');
});

test('the same app from another place is the same app, two apps with a common place are not', () => {
  const at = (id: string, others: string[] = []) => ({ ...offers({ key: 'x', parts: ['x'] }, [sampleHit('x:y')], nothing)[0]!, id, others: others.map((o) => ({ ...offers({ key: 'x', parts: ['x'] }, [sampleHit('x:y')], nothing)[0]!, id: o })) });
  expect(same(at('Mozilla.Firefox'), at('scoop:firefox', ['Mozilla.Firefox']))).toBe(true);
  expect(same(at('scoop:firefox', ['Mozilla.Firefox']), at('Mozilla.Firefox'))).toBe(true);
  expect(same(at('Mozilla.Firefox', ['scoop:firefox']), at('Other.Firefox', ['scoop:firefox']))).toBe(false);
});
