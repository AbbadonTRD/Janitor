import type { AiService, AiTrouble } from '../bridge/types.ts';
import type { Key } from '../texts/index.svelte.ts';

export const AI_NAMES: Record<AiService, string> = { ollama: 'Ollama', claude: 'Claude', chatGpt: 'ChatGPT' };

const TROUBLES: Record<AiTrouble, Key> = {
  off: 'aiTroubleOff',
  noKey: 'aiTroubleNoKey',
  wrongKey: 'aiTroubleWrongKey',
  noCredit: 'aiTroubleNoCredit',
  busy: 'aiTroubleBusy',
  offline: 'aiTroubleOffline',
  notRunning: 'aiTroubleNotRunning',
  noModel: 'aiTroubleNoModel',
  time: 'aiTroubleTime',
  answer: 'aiTroubleAnswer',
};

/** Why the AI said nothing, `{x}` is its name. Whatever is no code was an answer nobody could read. */
export const troubleText = (error: unknown): Key => new Map<unknown, Key>(Object.entries(TROUBLES)).get(error) ?? 'aiTroubleAnswer';
