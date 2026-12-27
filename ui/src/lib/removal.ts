import type { Answer, ItemState, Live, Outside, PreviewItem, RemovePreview, Run, RunItem, RunKind, RunPhase } from '../bridge/types.ts';
import type { Key } from '../texts/index.svelte.ts';
import { managerOf } from './managers.ts';

/** A sentence that still has to be put into the language of the person. */
export type Said = [key: Key, values?: Record<string, string | number>];

export interface Step {
  glyph: 'ask' | 'backup' | 'window' | 'remove';
  title: Said;
  text: Said;
  /** The person has to do something. */
  yours?: true;
}

/** Puts names in a row. */
export type Join = (names: string[]) => string;

export const going = (preview: RemovePreview): PreviewItem[] => preview.items.filter((i) => i.blocked === null);
export const staying = (preview: RemovePreview): PreviewItem[] => preview.items.filter((i) => i.blocked !== null);

/** What will happen, in the order it happens. */
export function steps(preview: RemovePreview, name: (id: string) => string, join: Join, yes: string, size: (kb: number) => string): Step[] {
  const items = going(preview);
  if (!items.length) return [];
  const names = (removal: PreviewItem['removal']) => items.filter((i) => i.removal === removal).map((i) => name(i.id));
  const [own, steam, bare] = [names('ownWindow'), names('steam'), names('noUninstaller')];
  const alone = items.length - own.length - steam.length - bare.length;
  // Several programs can share one window.
  const windows = Math.min(own.length, Math.max(1, preview.windows - steam.length));
  const out: Step[] = [];
  const questions = items.filter((i) => i.asksAgain).length + Number(preview.asksWindows);
  const found = items.flatMap((i) => i.settingsKb ?? []);
  const without = items.filter((i) => i.settingsKb === null).map((i) => name(i.id));
  const g = size(found.reduce((a, b) => a + b, 0));
  if (!found.length) out.push({ glyph: 'backup', title: ['stepNoSave'], text: ['savedNone'] });
  else out.push({ glyph: 'backup', title: ['stepSave'], text: without.length ? ['stepSaveSome', { g, L: join(without) }] : ['stepSaveText', { g }] });
  // One question at the start comes before the backup, the others belong to single programs.
  if (questions) out.splice(preview.asksWindows ? 0 : 1, 0, { glyph: 'ask', title: ['stepAsk', { b: yes }], text: ['stepAskText', { n: questions }], yours: true });
  if (preview.restorePoint) out.push({ glyph: 'backup', title: ['stepPoint'], text: ['stepPointText'] });
  if (own.length && own.length <= 2 && windows === own.length) out.push(...own.map((x): Step => ({ glyph: 'window', yours: true, title: ['stepWindow', { x }], text: ['stepWindowText'] })));
  else if (own.length) out.push({ glyph: 'window', yours: true, title: ['stepWindows', { n: windows }], text: [windows === 1 ? 'stepShared' : 'stepWindowsText', { L: join(own) }] });
  if (steam.length) out.push({ glyph: 'window', yours: true, title: ['stepSteam', { n: steam.length }], text: steam.length === 1 ? ['about', { x: steam[0]! }] : ['stepSteamText'] });
  if (alone) out.push({ glyph: 'remove', title: preview.items.length === 1 ? ['stepSilentIt'] : ['stepSilent', { n: alone }], text: ['stepSilentText'] });
  if (bare.length) out.push({ glyph: 'remove', title: ['stepBare', { L: join(bare) }], text: ['stepBareText', { n: bare.length }] });
  return out;
}

/** All codes of core and removal. `bare`: says nothing without its value. `valued`: says more with one. */
const NOTES: Record<string, { key: Key; bare?: true; valued?: Key }> = {
  running: { key: 'noteRunning', bare: true },
  exit: { key: 'noteExit', bare: true },
  hash: { key: 'noteHash' },
  busy: { key: 'noteBusy' },
  space: { key: 'noteSpace' },
  noEffect: { key: 'noteNoEffect' },
  reinstall: { key: 'noteReinstall' },
  stopped: { key: 'noteStopped' },
  locked: { key: 'noteLocked', valued: 'noteLockedFile' },
  interrupted: { key: 'noteInterrupted' },
  needsSetup: { key: 'noteSetup' },
  installerBusy: { key: 'noteInstallerBusy' },
  alreadyGone: { key: 'noteAlreadyGone' },
  entry: { key: 'noteEntry' },
  noUninstaller: { key: 'noteNoUninstaller' },
  byHand: { key: 'noteByHand' },
  unreadable: { key: 'noteUnreadable' },
  changed: { key: 'noteChanged' },
  driveMissing: { key: 'noteDrive' },
  noCommand: { key: 'noteNoCommand' },
  itself: { key: 'noteItself' },
  denied: { key: 'noteDenied' },
  ended: { key: 'noteEnded' },
  helperLost: { key: 'noteHelperLost' },
  start: { key: 'noteStart', bare: true },
  inUse: { key: 'noteInUse', valued: 'noteHeldBy' },
  refusesAdministrator: { key: 'noteRefuses' },
  cancelled: { key: 'noteCancelled' },
  offline: { key: 'noteOffline' },
  fileGone: { key: 'noteFileGone' },
  inFolder: { key: 'noteInFolder', bare: true },
  restartFirst: { key: 'noteRestartFirst' },
  notChecked: { key: 'noteNotChecked' },
  gone: { key: 'noteGone' },
  taken: { key: 'noteTaken' },
  link: { key: 'noteLink', bare: true },
  refused: { key: 'noteRefused' },
  stillThere: { key: 'noteStillInstalled' },
  notInstalled: { key: 'noteNotInstalled' },
  noBackup: { key: 'noteNoBackup' },
  noSettings: { key: 'noteNoSettings' },
  otherDrive: { key: 'noteOtherDrive' },
  halfway: { key: 'noteHalfway', bare: true },
  winget: { key: 'noteWinget', bare: true },
  needsOther: { key: 'noteNeedsOther' },
  installer: { key: 'noteInstaller', valued: 'noteInstallerHeld' },
  memory: { key: 'noteMemory' },
  forbidden: { key: 'noteForbidden' },
  notForThisPc: { key: 'noteNotForThisPc' },
  goesOn: { key: 'noteGoesOn' },
  source: { key: 'noteSource' },
  open: { key: 'noteOpen', bare: true },
  oldGone: { key: 'noteOldGone' },
  github: { key: 'noteGithub' },
  // What the other package managers say, and why one gives no answer.
  said: { key: 'noteSaid', bare: true },
  tool: { key: 'noteTool' },
  signer: { key: 'noteSigner' },
  needsHelper: { key: 'noteSetup' },
  slow: { key: 'noteSlow' },
  missing: { key: 'noteMissing' },
  tooBig: { key: 'noteTooBig' },
  notAList: { key: 'noteNotAList' },
};
/** What Janitor does between two tries. Only the line that moves says so. */
const WAYS: Record<string, Key> = { again: 'liveAgain', refresh: 'liveRefresh', freeing: 'liveFreeing', instead: 'liveInstead' };
const way = (item?: RunItem): Key | undefined => (item?.note && Object.hasOwn(WAYS, item.note) ? WAYS[item.note] : undefined);
/** What an older version wrote into the history before it knew these. */
const OLD: Record<string, string> = { 'winget:8A150104': 'needsOther', 'winget:8A150110': 'needsOther', 'winget:8A150006': 'installer' };

/** The sentence for a code. A code nobody knows is shown as it is. */
export function note(given: string, kind: RunKind = 'remove'): Said {
  const code = Object.hasOwn(OLD, given) ? OLD[given]! : given;
  if (code === 'noEffect' && brings(kind)) return ['noteStillOld'];
  const colon = code.indexOf(':');
  const [word, x] = colon < 0 ? [code, ''] : [code.slice(0, colon), code.slice(colon + 1)];
  const known = Object.hasOwn(NOTES, word) ? NOTES[word]! : null;
  return known && (x || !known.bare) ? [(x && known.valued) || known.key, { x }] : ['noteUnknown', { x: code }];
}

/** Why a run did not begin. */
export const startNote = (code: string): Said => (code === 'busy' ? ['startBusy'] : code === 'nothing' ? ['startNothing'] : note(code));

const STATES: Record<ItemState, Key> = {
  waiting: 'itemWaiting',
  running: 'itemRunning',
  done: 'itemDone',
  stillThere: 'itemStillThere',
  skipped: 'itemSkipped',
  failed: 'itemFailed',
  notSaved: 'itemNotSaved',
  restart: 'itemRestart',
};
export const itemState = (item: RunItem, { phase, kind }: Pick<Run, 'phase' | 'kind'>): Key =>
  item.state === 'waiting' && ENDED[phase] ? 'itemNotStarted' : (WORDS[kind].states[item.state] ?? STATES[item.state]);

interface Words {
  doing: Key;
  doingIt: Key;
  /** While one has its turn. */
  calm: Key;
  quiet: Key;
  done: Key;
  /** With only one, its name says more than a number. */
  one: Key;
  /** The same in the history. */
  past: Key;
  none: Key;
  restart: Key;
  states: Partial<Record<ItemState, Key>>;
}
const REMOVE: Words = { doing: 'removing', doingIt: 'removingIt', calm: 'nothingToDo', quiet: 'quietWarning', done: 'gone', one: 'goneIt', past: 'didRemove', none: 'denied', restart: 'restartNeeded', states: {} };
/** What a run is called, depending on what it does. */
const WORDS: Record<RunKind, Words> = {
  remove: REMOVE,
  restore: REMOVE,
  update: {
    doing: 'updating',
    doingIt: 'updatingIt',
    calm: 'nothingToDo',
    quiet: 'quietWarningInstall',
    done: 'updated',
    one: 'updatedIt',
    past: 'didUpdate',
    none: 'nothingUpdated',
    restart: 'restartToFinish',
    states: { done: 'itemUpdated', restart: 'itemAfterRestart' },
  },
  install: {
    doing: 'installing',
    doingIt: 'installingIt',
    calm: 'nothingToDo',
    quiet: 'quietWarningInstall',
    done: 'installedCount',
    one: 'installedIt',
    past: 'didInstall',
    none: 'nothingInstalled',
    restart: 'restartToFinish',
    states: { done: 'itemInstalled', restart: 'itemAfterRestart' },
  },
  uninstall: { ...REMOVE, done: 'packagesGone', past: 'didUninstall' },
};
/** Not a program in the list of Windows, so there is no backup of it. */
export const isPackage = (kind: RunKind) => brings(kind) || kind === 'uninstall';
const brings = (kind: RunKind) => kind === 'update' || kind === 'install';

const ENDED: Record<RunPhase, boolean> = { consent: false, backup: false, askNoPoint: false, working: false, done: true, denied: true, nothingSaved: true };
/** Nothing happens any more, only the result is left to read. */
export const isOver = (run: Pick<Run, 'phase'>): boolean => ENDED[run.phase];
export const isGone = (i: RunItem) => i.state === 'done' || i.state === 'restart';
const untouched = (i: RunItem) => i.state === 'waiting' || i.state === 'notSaved' || i.note === 'stopped';

export interface Action {
  answer: Answer;
  label: Key;
  main?: boolean;
  /** Something is being changed already, so it asks back. */
  sure?: boolean;
}

export interface Screen {
  title: Said;
  texts: Said[];
  actions: Action[];
  /** The person has to do something now. */
  yours: boolean;
  /** Windows asks about the helper of Janitor. */
  helper?: true;
}

const HELPER = 'janitor-helper.exe';

/** Windows only lets the program in front do this, and after a click that is Janitor. */
const SHOW_QUESTION: Action = { answer: 'showQuestion', label: 'showQuestion', main: true };
const SHOW: Action = { answer: 'showWindow', label: 'showWindow', main: true };

const QUIET_OUTSIDE: Outside = { asks: null, others: false };
const LIVE: Record<Live['step'], Key> = { preparing: 'livePreparing', downloading: 'liveDownloading', installing: 'liveInstalling', checking: 'liveChecking', saving: 'liveBackup', point: 'livePoint', removing: 'liveRemoving' };

/** Another installation is in the way. Once ours has begun to do something, that is over. */
const blocked = (run: Run, { others }: Outside): boolean =>
  brings(run.kind) && run.phase === 'working' && ((others && (!run.live || run.live.step === 'preparing')) || (run.current !== null && run.items[run.current]?.note === 'busy'));

export interface Progress {
  says: Said;
  amount: Said | null;
}
/** What happens right now, only what was really seen. */
export function progress(run: Run, size: (kb: number) => string, outside: Outside = QUIET_OUTSIDE): Progress {
  const { live, phase, kind } = run;
  const plain = (key: Key): Progress => ({ says: [key], amount: null });
  if (outside.asks) return plain('liveAsks');
  if (blocked(run, outside)) return plain('liveOthers');
  const between = way(run.items[run.current ?? -1]);
  // The other ways are short. A whole installation shows how far it is.
  const seen = between === 'liveInstead' && live && live.step !== 'preparing';
  if (between && !seen) return plain(between);
  if (phase === 'working' && (!live || live.step === 'installing') && kind === 'uninstall') return plain('liveRemoving');
  // Only winget has to start first.
  if (!live) return plain(phase === 'backup' ? 'liveBackup' : !brings(kind) ? 'liveRemoving' : managerOf(run.items[run.current ?? -1]?.id ?? '') ? 'livePreparing' : 'liveStart');
  const loading = (live.step === 'downloading' || live.step === 'saving') && live.totalKb > 0;
  return { says: [LIVE[live.step]], amount: loading ? ['liveSize', { x: size(live.doneKb), y: size(live.totalKb) }] : live.step === 'downloading' && live.doneKb > 0 ? ['liveLoaded', { x: size(live.doneKb) }] : null };
}

/** Cancelling is always possible. While something is being changed it asks back. */
const cancel = ({ kind, live }: Run, sure = !brings(kind) || live?.step === 'installing'): Action => ({ answer: 'cancel', label: 'cancel', ...(sure && { sure }) });

const after = (run: Run, which: (item: RunItem) => boolean): string[] => (isPackage(run.kind) && isOver(run) ? run.items.filter(which).map((i) => i.id) : []);
const missed = (i: RunItem) => i.state === 'failed' || i.state === 'skipped';
/** The ids of what can be tried again after a run. */
export const again = (run: Run): string[] => after(run, (i) => run.phase === 'denied' || (missed(i) && i.note !== 'goesOn' && i.note !== 'reinstall' && i.note !== 'fileGone'));
/** Those whose file is gone. The page of the maker may have a new one. */
export const withoutFile = (run: Run): string[] => after(run, (i) => i.state === 'failed' && i.note === 'fileGone');
/** The other package managers have none of their own, only the Store. */
const hasInstaller = (id: string) => (managerOf(id) ?? 'store') === 'store';
/** Those with an installer that failed by itself. Its own window says more than Janitor can. */
export const showable = (run: Run): string[] => after(run, (i) => hasInstaller(i.id) && i.state === 'failed' && /^(installer|winget|inUse|noEffect|open)(:|$)/.test(i.note ?? ''));
/** Those that only work without the old version. */
export const needsRemoval = (run: Run): string[] => after(run, (i) => i.state === 'failed' && i.note === 'reinstall');
/** Those that only have to be closed. */
export const stillOpen = (run: Run): string[] => after(run, (i) => i.state === 'failed' && /^open(:|$)/.test(i.note ?? ''));
/** Those that an update cannot find any more. They have to be installed again. */
const lost = (run: Run): string[] => after(run, (i) => i.note === 'oldGone');
/** What a new try starts with, and what comes as a run of its own after that. */
export const tries = (run: Run): { kind: 'update' | 'install' | 'uninstall'; ids: string[] }[] => {
  const install = lost(run);
  const same = again(run).filter((id) => !install.includes(id));
  return [{ kind: run.kind === 'install' || run.kind === 'uninstall' ? run.kind : 'update', ids: same } as const, { kind: 'install', ids: install } as const].filter((t) => t.ids.length);
};

/** What the right column says about a run. */
export function screen(run: Run, join: Join, yes: string, outside: Outside = QUIET_OUTSIDE): Screen {
  // Without an answer nothing goes on, so this comes before everything else.
  if (outside.asks && !isOver(run)) {
    const helper = outside.asks.file?.toLowerCase() === HELPER || run.phase === 'consent';
    const about = outside.asks.file ?? (run.current === null ? undefined : run.items[run.current]?.name);
    return {
      title: ['consent', { b: yes }],
      texts: [helper ? ['asksHelper'] : about ? ['asksFile', { x: about }] : ['asksNoFile']],
      actions: [SHOW_QUESTION, ...(run.phase === 'working' ? [cancel(run, false)] : [])],
      yours: true,
      ...(helper && { helper }),
    };
  }
  if (run.phase === 'working') return working(run, join, outside);
  return SCREENS[run.phase](run, join, yes);
}

const SCREENS: Record<Exclude<RunPhase, 'working'>, (run: Run, join: Join, yes: string) => Screen> = {
  consent: (_run, _join, yes) => ({ title: ['consent', { b: yes }], texts: [['asksHelper']], actions: [], yours: true, helper: true }),
  backup: () => ({ title: ['backup'], texts: [['backupText']], actions: [], yours: false }),
  askNoPoint: () => ({
    title: ['noPoint'],
    texts: [['noPointText']],
    actions: [
      { answer: 'goOn', label: 'goOn', main: true },
      { answer: 'cancel', label: 'cancel' },
    ],
    yours: true,
  }),
  denied: ({ kind }) => ({ title: [WORDS[kind].none], texts: [['deniedText']], actions: [], yours: false }),
  nothingSaved: () => ({ title: ['nothingSaved'], texts: [['nothingSavedText']], actions: [], yours: false }),
  done: ({ items, alsoGone, kind }, join) => {
    const words = WORDS[kind];
    const gone = items.filter(isGone).length;
    const texts: Said[] = [];
    const failed = items.filter((i) => i.state === 'failed').length;
    if (brings(kind)) {
      if (failed) texts.push(['notDone', { n: failed }]);
    } else if (gone && gone < items.length) texts.push(['stayed', { n: items.length - gone }]);
    if (!gone && !alsoGone.length && items.every(untouched)) texts.push(['nothingChanged']);
    if (alsoGone.length) texts.push(['alsoGone', { L: join(alsoGone) }]);
    if (items.some((i) => i.state === 'restart')) texts.push([words.restart]);
    if (saysItAll({ items })) {
      const { name, note: why } = items[0]!;
      return { title: [words.one, { x: name }], texts: why ? [note(why, kind), ...texts] : texts, actions: [], yours: false };
    }
    return { title: doneTitle(kind, gone), texts, actions: [], yours: false };
  },
};

/** Longer names would fill the whole column as a title. */
export const TITLE_ROOM = 36;

/** One program, and it went well: the title names it, a list below would only repeat that. */
export const saysItAll = ({ items }: Pick<Run, 'items'>): boolean => items.length === 1 && isGone(items[0]!) && items[0]!.name.length <= TITLE_ROOM;

/** How it ended in one line. */
const doneTitle = (kind: RunKind, gone: number, past = false): Said => (gone ? [past ? WORDS[kind].past : WORDS[kind].done, { n: gone }] : [WORDS[kind].none]);

/** A run in the history. */
export const ended = ({ kind, items }: Run): Said => doneTitle(kind, items.filter(isGone).length, true);

function working(run: Run, join: Join, outside: Outside): Screen {
  const { items, guide, pausing, kind } = run;
  const words = WORDS[kind];
  const item = run.current === null ? undefined : items[run.current];
  const x = item?.name ?? '';
  const more = items.filter((i) => i.state === 'waiting').length;
  const pause: Action[] = item && more && !pausing ? [{ answer: 'pause', label: 'pause' }] : [];

  // The uninstaller is over, whatever the guide said about its window.
  if (item?.state === 'stillThere') {
    // It went without a window until now, so there is none to open again.
    const [, first, why] = /^(byHand:)?(.*)$/.exec(item.note ?? '')!;
    return {
      title: ['stillThere', { x }],
      texts: [[first ? 'byHandText' : 'stillThereText'], ...(why ? [note(why)] : [])],
      actions: [
        { answer: 'again', label: first ? 'openIts' : 'again', main: true },
        { answer: 'skip', label: 'skip' },
        { answer: 'stopAll', label: 'stopAll' },
      ],
      yours: true,
    };
  }
  if (guide?.quiet)
    return {
      title: ['quiet'],
      texts: [['quietText'], [words.quiet, { x: guide.covers.length > 1 ? join(guide.covers) : x || guide.vendor }]],
      actions: [...(guide.window ? [SHOW] : []), { answer: 'wait', label: 'wait', main: !guide.window }, { answer: 'endAndGoOn', label: 'endAndGoOn' }],
      yours: true,
    };
  const after: Said[] = pausing ? [['pausing']] : [];
  if (guide) {
    const covers: Said[] = guide.covers.length > 1 ? [['guideCovers', { L: join(guide.covers) }]] : x && x !== guide.vendor ? [['about', { x }]] : [];
    return {
      title: guide.button ? ['guideButton', { x: guide.vendor, b: guide.button }] : ['guideFollow', { x: guide.vendor }],
      texts: [...(item?.note === 'byHand' ? [note(item.note)] : []), ...covers, ...after],
      actions: [SHOW, ...pause, cancel(run)],
      yours: true,
    };
  }
  return {
    title: item ? [words.doingIt, { x }] : [words.doing],
    texts: [...(item?.note && !way(item) && !blocked(run, outside) ? [note(item.note, kind)] : []), ...(pausing ? after : item ? [...(more ? [['thenMore', { n: more }] as Said] : run.items.length > 1 ? [['lastOne'] as Said] : [])] : []), [blocked(run, outside) ? 'othersText' : item ? words.calm : 'nothingToDo']],
    actions: [...pause, cancel(run)],
    yours: false,
  };
}
