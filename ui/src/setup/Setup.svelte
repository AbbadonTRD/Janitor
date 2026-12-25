<script lang="ts">
  import { tick } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { paint } from '../lib/color.ts';
  import { setRegion, size } from '../lib/format.ts';
  import Glyph from '../parts/Glyph.svelte';
  import { setLanguage } from '../texts/index.svelte.ts';
  import { bridge, type Phase, type Programs, type Row, type Start, type Stopped } from './bridge.ts';
  import picture from './janitor.png';
  import { choose, say, type Key } from './texts.ts';

  /** The work takes less than a second. Slower than that, so that the eye can follow. */
  const FULL = 1400;

  let start = $state.raw<Start | null>(null);
  let programs = $state.raw<Programs | null>(null);
  let page = $state<'start' | 'busy' | 'stopped' | 'report' | 'sent' | 'end'>('start');
  let phase = $state<'closing' | 'asking' | 'working'>('asking');
  let stopped = $state.raw<Stopped | null>(null);
  let desktop = $state(false);
  let keep = $state<'keep' | 'all'>('keep');
  let hidden = $state(false);
  let left = $state(false);
  let details = $state('');
  let contact = $state('');
  let sending = $state(false);
  let trouble = $state<Key | null>(null);
  let number = $state('');
  /** What really happened, and how much of it the fill shows. */
  let done = $state(0);
  let shown = $state(0);
  /** The row of Janitor has its room. */
  let there = $state(false);
  let still = $state(true);
  let heading = $state<HTMLElement>();

  const language = $derived(choose(start?.settings.language ?? null, start?.displayLanguage ?? 'en'));
  const t = $derived(say(language));
  const mode = $derived(start?.mode ?? 'install');
  const away = $derived(mode === 'remove');
  const offers = $derived(mode !== 'newer' && mode !== 'nothing');
  const had = $derived(mode !== 'install' && mode !== 'nothing');
  const settled = $derived(page === 'end');
  const count = $derived((programs?.count ?? 0) + (settled ? (away ? 0 : 1) : had ? 1 : 0));
  const dark = matchMedia('(prefers-color-scheme: dark)');

  const VERB = { install: 'installDo', update: 'updateDo', repair: 'repairDo', remove: 'removeDo' } as const;
  const RUNS = { install: 'installing', update: 'updating', repair: 'installing', remove: 'removing' } as const;
  const work = $derived(mode as keyof typeof VERB);
  const steps = $derived<Key[]>([
    ...(start?.open ? (['stepClose'] as const) : []),
    'stepAsk',
    ...(away ? (['stepDelete', 'stepClear'] as const) : ([mode === 'install' ? 'stepCopy' : 'stepSwap', 'stepEnter'] as const)),
  ]);
  const now = $derived.by(() => {
    const ask = steps.indexOf('stepAsk');
    if (phase === 'closing') return 0;
    if (phase === 'asking') return ask;
    return shown < 0.8 ? ask + 1 : shown < 1 ? ask + 2 : ask + 3;
  });
  const sub = $derived(
    page === 'busy' ? (phase === 'working' ? t(RUNS[work]) : phase === 'asking' ? t('waits') : '') : mode === 'install' || mode === 'nothing' ? t('notYet') : t('version', { x: start?.installed ?? '' }),
  );
  const why = $derived<[Key, Key, Key]>(
    stopped?.why === 'denied'
      ? ['denied', 'deniedSay', 'again']
      : stopped?.why === 'open'
        ? ['stillOpen', 'stillOpenSay', 'retry']
        : stopped?.why === 'place'
          ? ['unsafe', 'unsafeSay', 'retry']
          : ['failed', away ? 'failedRemove' : stopped?.why === 'lost' ? 'lostInstall' : 'failedInstall', 'retry'],
  );
  const result = $derived.by((): [string, string] => {
    if (away) {
      const rest = left ? t('removedLeft', { x: '%LOCALAPPDATA%\\Janitor' }) : keep === 'keep' ? t('removedKept') : '';
      return [t('removed'), `${t('removedSay', { n: programs?.count ?? 0 })} ${rest}`.trim()];
    }
    if (mode !== 'install') return [t('updated'), t('updatedSay', { x: start!.version })];
    const before = programs?.above.at(-1)?.name;
    return [t('installed'), before ? t('installedAfter', { x: before }) : t('installedSay')];
  });

  $effect(() => {
    document.documentElement.lang = language;
    document.title = t('title');
  });

  function look() {
    const { brightness = 'auto', color = 'night', customColor = '#d2478f' } = start?.settings ?? {};
    paint(brightness === 'auto' ? dark.matches : brightness === 'dark', color, customColor);
  }
  dark.addEventListener('change', look);

  const frame = () => new Promise<number>((next) => requestAnimationFrame(next));

  /** Moves the fill to what is done, never faster than the eye. */
  async function follow() {
    let last = performance.now();
    while (shown < 1 && page === 'busy') {
      const time = await frame();
      shown = prefersReducedMotion.current ? done : Math.min(done, shown + Math.max(0, time - last) / FULL);
      last = time;
    }
  }

  async function turn(to: typeof page) {
    page = to;
    await tick();
    heading?.focus({ preventScroll: true });
  }

  async function go() {
    [done, shown, hidden, stopped, phase] = [0, 0, false, null, start?.open ? 'closing' : 'asking'];
    void turn('busy');
    const seen = follow();
    try {
      if (away) left = !(await bridge.remove(keep === 'all'));
      else await bridge.install(desktop);
      [phase, done] = ['working', 1];
      await seen;
      await turn('end');
    } catch (e) {
      stopped = typeof e === 'object' && e !== null && 'why' in e ? (e as Stopped) : { why: 'windows', what: String(e) };
      // Janitor may have been opened or closed in the meantime.
      const next = await bridge.start().catch(() => start!);
      // Taken off the list is not all there is to remove, so another try still removes.
      start = away && next.mode === 'nothing' ? { ...start!, open: next.open } : next;
      await turn('stopped');
    }
  }

  const REFUSED: Record<string, Key> = { offline: 'notReached', busy: 'tooMany' };

  /** Whoever cannot send it from here gets it filled in on GitHub. */
  async function report() {
    if (!start?.sends) return void bridge.report(work, stopped?.what ?? '');
    trouble = null;
    details = await bridge.reportDetails(work, stopped?.what ?? '');
    await turn('report');
  }
  /** This button comes up where «Das melden» was, and the second half of a double click has not read anything. */
  const inPublic = (e: MouseEvent) => e.detail < 2 && bridge.report(work, stopped?.what ?? '');
  async function send() {
    if (sending) return;
    [sending, trouble] = [true, null];
    try {
      number = await bridge.sendReport(work, stopped?.what ?? '', contact.trim());
      contact = '';
      await turn('sent');
    } catch (e) {
      trouble = REFUSED[String(e)] ?? 'notTaken';
    }
    sending = false;
  }

  function hear(next: Phase) {
    if (next === 'asking') phase = 'asking';
    else [phase, done] = ['working', next.working];
  }

  async function begin() {
    await bridge.onPhase(hear);
    start = await bridge.start();
    look();
    setLanguage(language);
    setRegion(start.region);
    there = had;
    await tick();
    bridge.show();
    programs = await bridge.programs();
    await tick();
    await frame();
    still = false;
    if (!there) setTimeout(() => (there = offers), 350);
  }
  look();
  void begin();

  const focus = (node: HTMLElement) => {
    heading = node;
  };
</script>

{#snippet row(p: Row)}
  <div class="line">
    <img class="icon {p.plate}" src={bridge.icon(p)} alt="" />
    <span class="clip">{p.name}</span>
    {#if p.sizeKb !== null}<span class="num">{size(p.sizeKb)}</span>{/if}
  </div>
{/snippet}

{#snippet shield()}<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M7 1.2 12 3v3.6c0 3-2 5.2-5 6.2-3-1-5-3.2-5-6.2V3z" /></svg>{/snippet}

<div id="setup" class={{ still, settled, gone: settled && away, busy: page === 'busy' && phase === 'working', whole: had && page !== 'busy' }} style:--done={away ? 1 - shown : shown}>
  <header class="title" data-tauri-drag-region>
    <b>{t('title')}</b>
    <div>
      <button aria-label={t('minimize')} onclick={bridge.minimize}><Glyph name="minimize" /></button>
      <button aria-label={t('close')} onclick={bridge.close}><Glyph name="exit" /></button>
    </div>
  </header>

  <div class="middle">
    <h2>{programs ? t('count', { n: count }) : ''}</h2>
    <div class={['list', programs && 'read']} aria-hidden="true">
      <div class="others above">{#each programs?.above ?? [] as p (p.icon)}{@render row(p)}{/each}</div>
      <div class={['own', there && 'there']}>
        <div class="fill"></div>
        <div class="face">
          <img src={picture} alt="" />
          <div>
            <span class="name">Janitor</span>
            <span class="sub">{sub}</span>
          </div>
          <span class="num">{start ? size(start.sizeKb) : ''}</span>
        </div>
      </div>
      <div class="others">{#each programs?.below ?? [] as p (p.icon)}{@render row(p)}{/each}</div>
    </div>
  </div>

  <main class="right">
    {#if start}
      {#key page}
        <section class="page">
          {#if page === 'busy'}
            <h1 tabindex="-1" {@attach focus}>{t(RUNS[work])}</h1>
            <ol class="steps">
              {#each steps as step, i (step)}<li class={{ ok: i < now, now: i === now }}>{t(step)}</li>{/each}
            </ol>
            {#if phase === 'asking'}
              <div class="foot">
                <p role="status">{t(hidden ? 'notShown' : 'asking')}</p>
                <button class="button" onclick={async () => (hidden = !(await bridge.showQuestion()))}>{t('showQuestion')}</button>
              </div>
            {/if}
          {:else if page === 'stopped'}
            <h1 tabindex="-1" {@attach focus}>{t(why[0])}</h1>
            <p>{t(why[1])}</p>
            {#if stopped?.what}<dl class="tall"><dt>{t('reason')}</dt><dd>{stopped.what}</dd></dl>{/if}
            <div class="foot">
              <button class="button main" onclick={go}>{@render shield()}{t(why[2])}</button>
              {#if stopped?.why === 'windows' || stopped?.why === 'lost'}<button class="button" onclick={report}>{t('report')}</button>{/if}
              <button class="button" onclick={bridge.close}>{t('cancel')}</button>
            </div>
          {:else if page === 'report'}
            <h1 tabindex="-1" {@attach focus}>{t('report')}</h1>
            {#if trouble}<p role="alert">{t(trouble)}</p>{:else}<p>{t('reportSay')}</p>{/if}
            <pre>{details}</pre>
            <label class="contact">{t('contact')}<input type="text" maxlength="120" autocomplete="off" spellcheck="false" bind:value={contact} /></label>
            <div class="foot">
              <button class="button main" aria-disabled={sending || undefined} onclick={send}>{t(sending ? 'sending' : 'send')}</button>
              <button class="button" onclick={inPublic}>{t('inPublic')}</button>
              <button class="button" onclick={() => turn('stopped')}>{t('back')}</button>
            </div>
          {:else if page === 'sent'}
            <h1 tabindex="-1" {@attach focus}>{t('arrived')}</h1>
            <p role="status">{t('arrivedSay', { x: number })}</p>
            <div class="foot">
              <button class="button main" onclick={bridge.close}>{t('close')}</button>
              <button class="button" onclick={() => turn('stopped')}>{t('back')}</button>
            </div>
          {:else if page === 'end'}
            <h1 tabindex="-1" {@attach focus}>{result[0]}</h1>
            <p role="status">{result[1]}</p>
            <div class="foot">
              {#if away}
                <button class="button main" onclick={bridge.close}>{t('close')}</button>
              {:else}
                <button class="button main" onclick={async () => (await bridge.openJanitor()) && bridge.close()}>{t('open')}</button>
                <button class="button" onclick={bridge.close}>{t('close')}</button>
              {/if}
            </div>
          {:else}
            <h1 tabindex="-1" {@attach focus}>{t(mode, { x: start.version })}</h1>
            <p>{t(`${mode}Say`, { x: start.version, y: start.installed ?? '' })}</p>
            {#if mode === 'install'}
              <dl>
                <dt>{t('folder')}</dt>
                <dd>{start.folder}</dd>
                <dt>{t('space')}</dt>
                <dd>{t('spaceSay', { x: size(start.sizeKb), y: size(start.freeKb) })}</dd>
              </dl>
              <label class="check"><input type="checkbox" bind:checked={desktop} />{t('desktop')}</label>
            {:else if away}
              <fieldset class="picks">
                <legend class="hidden">{t('removeWhat')}</legend>
                <label class="pick"><input type="radio" value="keep" bind:group={keep} /><b>{t('keep')}</b><span>{t('keepSay')}</span></label>
                <label class="pick">
                  <input type="radio" value="all" bind:group={keep} /><b>{t('all')}</b>
                  <span>{t(start.backups === 0 ? 'allSay' : start.backups === 1 ? 'allOne' : 'allMany', { n: start.backups })}</span>
                </label>
              </fieldset>
            {/if}
            <div class="foot">
              {#if offers}
                <p>{start.open ? `${t('closes')} ` : ''}{t('asks')}</p>
                <button class="button main" onclick={go}>{@render shield()}{t(VERB[work])}</button>
                <button class="button" onclick={bridge.close}>{t(mode === 'update' ? 'later' : 'cancel')}</button>
              {:else}
                <button class="button main" onclick={bridge.close}>{t('close')}</button>
              {/if}
            </div>
          {/if}
        </section>
      {/key}
    {/if}
  </main>
</div>
