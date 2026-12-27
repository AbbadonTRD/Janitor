<script lang="ts">
  import type { ComponentProps } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import { nameOf } from '../lib/managers.ts';
  import { note, startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import { more } from '../texts/managers.ts';
  import Commands from './Commands.svelte';
  import Steps from './Steps.svelte';

  const { managers } = app;
  const key = $derived(managers.shown);
  const row = $derived(key ? managers.row(key) : null);
  const name = $derived(key ? nameOf(key) : '');
  const linux = $derived(row?.needs === 'linux');
  const missing = $derived(row !== null && !row.there && row.gets.length > 0);
  const comes = $derived(row !== null && managers.comes(row, app.taken) && app.settings.managers[row.key] === true);
  const packages = $derived((key && managers.known[key]?.packages.filter((p) => p.canGo).length) || 0);
  const trouble = $derived(row?.on && key ? (managers.troubles[key] ?? null) : null);

  /** What it is a part of, and what it needs. */
  const PART_OF: Record<string, string> = { npm: 'Node.js', pip: 'Python', cargo: 'Rust', dotnet: '.NET SDK' };
  const along = $derived(!row || !missing || linux ? null : (PART_OF[row.key] ?? (row.gets.length > 1 ? 'Node.js' : null)));

  /** The program behind it. Without exactly one, Janitor does not guess. */
  let behind = $state.raw<{ key: string; id: string | null } | null>(null);
  $effect(() => {
    if (!row?.there) return;
    const asked = row.key;
    bridge.managerProgram(asked).then((id) => (behind = { key: asked, id }), console.error);
  });
  const program = $derived(behind && behind.key === key ? (app.programs.find((p) => p.id === behind!.id && p.removal !== 'driveMissing') ?? null) : null);

  type Step = ComponentProps<typeof Steps>['steps'][number];
  const steps = $derived.by((): Step[] => {
    if (!row || !missing) return [];
    if (linux)
      return [
        { glyph: 'ask', title: t('asksOnce'), text: t('mayAskOnce'), yours: true },
        { glyph: 'install', title: t('linuxSets'), text: t('linuxSetsText') },
        { glyph: 'update', title: t('linuxRestart'), text: t('linuxRestartText'), yours: true },
      ];
    const from = row.folder ? t('getsScoop', { x: row.folder }) : t('getsWinget');
    return [
      ...(row.folder ? [] : [{ glyph: 'ask' as const, title: t('mayAskTitle'), text: t('mayAskOnce'), yours: true }]),
      { glyph: 'install', title: t('getsIt'), text: along ? `${from} ${t('comesAlong', { x: along })}` : from },
      { glyph: 'done', title: t('thenOn'), text: t('thenOnText') },
      { glyph: 'backup', title: t('offKeeps'), text: t('offKeepsText') },
    ];
  });

  const OF_WINDOWS = ['store', 'powershell'];

  function showPackages() {
    managers.source = key!;
    app.open('packages');
  }
  function remove(id: string) {
    app.wanted = id;
    app.selection.clear();
    app.previewRemove(id);
  }
</script>

{#if !key || (!row && key !== 'winget')}
  <div class="about">
    <h2 tabindex="-1">{t('managers')}</h2>
    <p>{t('managersIntro')}</p>
  </div>
{:else}
  <div class="about">
    <h2 tabindex="-1">{name}</h2>
    <p>{more(key)}</p>
  </div>
  <div class="do">
    {#if app.startError !== null}<p class="notice" role="alert">{t('startFailed')} {t(...startNote(app.startError))}</p>{/if}
    {#if row && comes}
      <p class="small">{t('taken')}</p>
    {:else if row && managers.asks === key}
      <p role="alert"><b>{t('chocoAsk')}</b></p>
      <div class="buttons">
        <button class="button main" onclick={() => app.switchManager(key, true)}>{t(row.there ? 'switchOn' : 'installIt')}</button>
        <button class="button" onclick={() => (managers.asks = null)}>{t('cancel')}</button>
      </div>
    {:else if row && (missing || (row.there && !row.on))}
      <div class="buttons">
        <button class="button main" onclick={() => (key === 'choco' ? (managers.asks = key) : app.switchManager(key, true))}>
          {linux ? t('setUpLinux') : missing ? t('getIt', { x: name }) : t('switchOn')}
        </button>
      </div>
    {:else if trouble && !managers.reading.includes(key)}
      <div class="buttons"><button class="button main" onclick={() => managers.read(key)}>{t('tryAgain')}</button></div>
    {/if}
    {#if row?.there && !comes && managers.asks !== key && (packages || program)}
      <div class="buttons">
        {#if packages}<button class="button" onclick={showPackages}>{t('showPackages')}</button>{/if}
        {#if program}<button class="button" onclick={() => remove(program.id)}>{t('removeIt', { x: program.name })}</button>{/if}
      </div>
      {#if program}<p class="small">{key === 'npm' ? t('nodeGoes') : ''} {packages ? t('managerGoes', { x: name, n: packages }) : ''}</p>{/if}
    {/if}
  </div>
  <div class="body">
    {#if trouble}<p class="notice" role="alert"><b>{t('noAnswer')}</b> {t(...note(trouble))}</p>{/if}
    {#if row?.needs === 'linker'}<p class="notice">{t('linkerMissing')}</p>{/if}
    {#if steps.length}<Steps {steps} />{/if}
    {#if key === 'scoop' && row?.there}<p>{t('scoopStays')}</p>{/if}
    {#if OF_WINDOWS.includes(key)}<p>{t('ofWindows')}</p>{/if}
    {#if row && !row.there && !row.gets.length}<p>{t('onlyByHand')}</p>{/if}
    {#if key !== 'winget'}<div><button class="link" onclick={() => bridge.openHomepage(key).catch(console.error)}>{t('homepage')}</button></div>{/if}
    {#if row?.commands.length}<Commands count={row.commands.length} read={() => row.commands} />{/if}
  </div>
{/if}
