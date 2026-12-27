<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import { bundle } from '../lib/bundle.svelte.ts';
  import { join } from '../lib/format.ts';
  import { glass } from '../lib/glass.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import { command } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import { note, startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { installSteps } from '../lib/steps.ts';
  import { t } from '../texts/index.svelte.ts';
  import Commands from './Commands.svelte';
  import Steps from './Steps.svelte';

  let { narrow }: { narrow: boolean } = $props();

  const opened = $derived(bundle.opened);
  const { entries, ids, along, turns } = $derived(bundle.plan);
  const missing = $derived(entries.filter((e) => e.state !== 'here').length);
  const coming = $derived(entries.filter((e) => e.state === 'comes').map((e) => e.app));
  /** The question before Chocolatey is switched on. */
  let asks = $state(false);
  $effect(() => {
    if (!bundle.risky) asks = false;
  });
  function install() {
    if (app.starting) return;
    if (bundle.risky && !asks) return void (asks = true);
    asks = false;
    void bundle.install();
  }

  // Whoever chooses an app goes on, and a run has more to say.
  const before = untrack(() => market.wanted);
  $effect(() => {
    if (market.wanted !== before) bundle.hush();
  });
  onDestroy(() => bundle.hush());

  const lines = async () => {
    const all = ids.map(async (id) => {
      const own = coming.find((a) => a.id === id);
      return own && !managerOf(id) ? command(own) : bridge.packageCommand('install', id);
    });
    return (await Promise.all(all)).filter((line) => line !== null);
  };
</script>

<aside id="right" class="shop" aria-label={t('whatToDo')} {@attach narrow && glass}>
  {#if bundle.trouble}
    {const { what, note: code } = $derived(bundle.trouble)}
    <div class="about">
      <h2 tabindex="-1">{t(what === 'save' ? 'listFailed' : 'listNotOpen')}</h2>
      <p role="alert">{t(...note(code))}</p>
    </div>
    <div class="do">
      <div class="buttons">
        {#if what === 'open'}<button class="button main" onclick={() => bundle.choose()}>{t('otherFile')}</button>{/if}
        <button class="button" onclick={() => bundle.hush()}>{t('close')}</button>
      </div>
    </div>
  {:else if bundle.opening}
    <div class="about">
      <h2 tabindex="-1">{t('appList')}</h2>
      <p role="status">{t('listReading')}</p>
    </div>
    <div class="do">
      <div class="buttons"><button class="button" onclick={() => bundle.hush()}>{t('cancel')}</button></div>
    </div>
  {:else if bundle.saving}
    <div class="about">
      <h2 tabindex="-1">{t('appList')}</h2>
      <p role="status">{t('listSaving')}</p>
    </div>
  {:else if bundle.saved}
    {const { file, apps, left, silent, off } = $derived(bundle.saved)}
    <div class="about">
      <h2 tabindex="-1">{t('listSaved', { n: apps })}</h2>
      <p role="status">{t('listSavedIn', { x: file })}</p>
    </div>
    <div class="do">
      <div class="buttons"><button class="button" onclick={() => bundle.hush()}>{t('close')}</button></div>
    </div>
    {#if left.length || silent.length || off.length}
      <div class="body">
        {#if silent.length}<p>{t('withoutAnswer', { L: join(silent.map(nameOf)) })}</p>{/if}
        {#if off.length}<p>{t('listOff', { L: join(off.map(nameOf)) })}</p>{/if}
        {#if left.length}<p class="small">{t('listLeft', { L: join(left) })}</p>{/if}
      </div>
    {/if}
  {:else if opened}
    <div class="about">
      <h2 tabindex="-1">{!entries.length ? t('appList') : missing ? t('listMissing', { n: missing, m: entries.length }) : t('listAllHere')}</h2>
      {#if !entries.length}<p>{t('listEmpty')}</p>{:else if coming.length > 1}<p>{t('listHint')}</p>{/if}
    </div>
    <div class="do">
      {#if app.startError !== null}<p class="notice" role="alert">{app.startError === 'noWinget' ? t('noWinget') : t(...startNote(app.startError))}</p>{/if}
      {#if asks}
        <p role="alert"><b>{t('chocoAsk')}</b></p>
        <div class="buttons">
          <button class="button main" onclick={install}>{t('switchOn')}</button>
          <button class="button" onclick={() => (asks = false)}>{t('cancel')}</button>
        </div>
      {:else}
        <div class="buttons">
          {#if coming.length}
            <button class="button main" aria-disabled={app.starting || undefined} onclick={install}>{t('installSome', { n: coming.length })}</button>
          {/if}
          <button class="button" onclick={() => bundle.close()}>{t(coming.length ? 'cancel' : 'close')}</button>
        </div>
      {/if}
      {#if app.running && !app.starting && coming.length}<p class="small">{t('startsAfter')}</p>{/if}
    </div>
    <div class="body">
      <Steps
        steps={[
          ...installSteps(coming, along, turns),
          ...(opened.commands ? [{ glyph: 'report' as const, title: t('listCommands'), text: t('listCommandsText') }] : []),
          ...(opened.ignored.length ? [{ glyph: 'report' as const, title: t('listIgnored'), text: join(opened.ignored) }] : []),
        ]}
      />
      {#if coming.length}
        <p class="small">{t('terms')}</p>
        <Commands count={ids.length} read={lines} />
      {/if}
    </div>
  {/if}
</aside>
