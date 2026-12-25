import { expect, test } from 'vitest';
import { AI_SERVICES, AI_TROUBLES } from '../bridge/types.ts';
import { setLanguage, t } from '../texts/index.svelte.ts';
import { AI_NAMES, troubleText } from './ai.ts';

/** The same list as in ai/src/tests.rs, `the_codes_for_the_page`. */
const CODES = ['off', 'noKey', 'wrongKey', 'noCredit', 'busy', 'offline', 'notRunning', 'noModel', 'time', 'answer'];

test('every code of Rust has its own text', () => {
  expect([...AI_TROUBLES]).toEqual(CODES);
  for (const language of ['de', 'en', 'fr', 'it'] as const) {
    setLanguage(language);
    const texts = CODES.map((code) => t(troubleText(code), { x: 'Claude' }));
    expect(new Set(texts).size, language).toBe(CODES.length);
    for (const text of texts) expect(text).toMatch(/^[^{}]{20,}\.$/);
  }
});

test('anything else is an answer that could not be read', () => {
  for (const odd of [undefined, null, 'later', 'toString', new TypeError('ai[0].text')]) expect(troubleText(odd)).toBe(troubleText('answer'));
});

test('every service has a name', () => {
  expect(AI_SERVICES.map((s) => AI_NAMES[s])).toEqual(['Ollama', 'Claude', 'ChatGPT']);
});
