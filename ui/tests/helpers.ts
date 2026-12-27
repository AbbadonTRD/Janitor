import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Fixture } from '../src/bridge/fixture.ts';
import type { Listeners, Settings } from '../src/bridge/types.ts';
import type { SetupFixture } from '../src/setup/bridge.ts';

const ROOT = join(import.meta.dirname, '..', 'dist-fixture');

const serve = (page: Page) =>
  page.route('http://janitor.test/**', (route) => {
    const path = join(ROOT, new URL(route.request().url()).pathname.replace(/\/$/, '/index.html'));
    return existsSync(path) ? route.fulfill({ path }) : route.fulfill({ status: 404 });
  });

/** Opens the built UI without a server. The fixture replaces what Rust would send. */
export async function open(page: Page, fixture: Fixture = {}, until: 'page' | 'list' = 'list'): Promise<void> {
  // The page reads the newest one, also when a test opens it twice.
  await page.addInitScript((f) => void (window.__FIXTURE__ = f), fixture);
  await serve(page);
  await page.goto('http://janitor.test/');
  await page.waitForFunction((mark) => window.__CALLS__?.some(([name, what]) => name === 'mark' && what === mark), until);
}

/** Another size of the window, and the page is drawn in it. On a busy PC a test would otherwise measure in between. */
export async function resize(page: Page, width: number, height: number): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.waitForFunction((w) => innerWidth === w, width);
  await page.evaluate(() => new Promise((drawn) => requestAnimationFrame(() => requestAnimationFrame(drawn))));
}

/** Opens the page of the installer in a window of its size. */
export async function openSetup(page: Page, fixture: SetupFixture = {}): Promise<void> {
  await page.setViewportSize({ width: 880, height: 560 });
  await page.addInitScript((f) => void Object.assign(window, { __FIXTURE__: f }), fixture);
  await serve(page);
  await page.goto('http://janitor.test/setup.html');
  await page.locator('#setup:not(.still)').waitFor();
}

/** Every call to the bridge as short text, for example "set sort". */
export async function calls(page: Page): Promise<string[]> {
  return (await page.evaluate(() => window.__CALLS__)).map((call) => call.filter((part) => typeof part === 'string').join(' '));
}

/** The keys of all saved settings, in order. */
export async function saved(page: Page): Promise<string[]> {
  return (await page.evaluate(() => window.__CALLS__)).filter(([name]) => name === 'set').map(([, key]) => String(key));
}

/** The value a setting was saved with last. */
export async function savedValue<K extends keyof Settings>(page: Page, key: K): Promise<Settings[K] | undefined> {
  return page.evaluate((k) => window.__CALLS__.findLast(([name, own]) => name === 'set' && own === k)?.[2], key) as Promise<Settings[K] | undefined>;
}

/** Plays an event from Rust. */
export async function send<K extends keyof Listeners>(page: Page, event: K, data: Parameters<Listeners[K]>[0]): Promise<void> {
  await page.evaluate(([e, d]) => window.__SEND__(e as K, d as Parameters<Listeners[K]>[0]), [event, data] as const);
}

/** What a call was given, for example the ids of `startRemove`. One entry per call. */
export async function given(page: Page, name: string): Promise<unknown[]> {
  return (await page.evaluate(() => window.__CALLS__)).filter(([own]) => own === name).map(([, what]) => what);
}

/** Changes what the fixture answers from now on. */
export async function answerWith(page: Page, fixture: Partial<Fixture>): Promise<void> {
  await page.evaluate((f) => void Object.assign(window.__FIXTURE__, f), fixture);
}
