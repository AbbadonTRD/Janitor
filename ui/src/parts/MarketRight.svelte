<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { join } from '../lib/format.ts';
  import { glass } from '../lib/glass.ts';
  import { command, onGithub, SETS } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import { startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { describe } from '../texts/apps.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';
  import Steps from './Steps.svelte';

  let { narrow }: { narrow: boolean } = $props();

  const chosen = $derived(market.chosen);
  const only = $derived(chosen.length === 1 ? chosen[0]! : null);
  const about = $derived(only && market.about?.id === only.id ? market.about.is : null);
  const text = $derived(only ? (about?.text ?? describe(only.id)) : null);

  const fromWinget = $derived(chosen.filter((c) => !c.extra).length);
  const skills = $derived(chosen.filter((c) => c.group === 'skills'));
  const direct = $derived(chosen.filter((c) => c.extra && c.group !== 'skills'));
  const fromGithub = $derived(direct.filter(onGithub));
  const signed = $derived(direct.filter((c) => !onGithub(c)));

  /** Through the helper: then it is known for sure. */
  const once = $derived(chosen.filter((c) => c.asksOnce).length);

  let copy = $state<'copy' | 'copied' | 'copyFailed'>('copy');
  $effect(() => {
    if (only) void market.ask(only.id);
  });
  $effect(() => {
    void chosen;
    copy = 'copy';
  });

  async function copyCommands() {
    copy = await navigator.clipboard.writeText(chosen.map(command).join('\r\n')).then(
      () => 'copied' as const,
      () => 'copyFailed' as const,
    );
  }
  /** Parts of a chosen collection that need no installation. */
  const there = $derived([
    ...new Set(
      SETS.map(({ ids }) => ids.flatMap((id) => market.apps?.find((a) => a.id === id) ?? []))
        .filter((all) => all.some((a) => a.installed === null) && all.every((a) => a.installed !== null || market.has(a.id)))
        .flatMap((all) => all.filter((a) => a.installed !== null).map((a) => a.name)),
    ),
  ]);
  /** What was just opened must not stay hidden below the edge. */
  function show({ currentTarget: e }: Event & { currentTarget: HTMLDetailsElement }) {
    if (e.open) e.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
</script>

<!-- Without the explanation there is nothing to say in a small window, so the list gets the room. -->
<aside id="right" class={['shop', { quiet: !chosen.length && !app.settings.installHelp }]} aria-label={t('whatToDo')} {@attach narrow && glass}>
  {#if chosen.length}
    <div class="about">
      <h2 tabindex="-1">{only ? only.name : t('appsSelected', { n: chosen.length })}</h2>
      {#if there.length}<p>{t('alreadyHere', { L: join(there) })}</p>{/if}
    </div>
    <div class="do">
      {#if app.startError !== null}<p class="notice" role="alert">{app.startError === 'noWinget' ? t('noWinget') : t(...startNote(app.startError))}</p>{/if}
      <div class="buttons">
        <button class="button main" aria-disabled={app.starting || undefined} onclick={() => market.install()}>{t('installSome', { n: chosen.length })}</button>
        <button class="button" onclick={() => (market.wanted = [])}>{t('clearSelection')}</button>
      </div>
      {#if app.running && !app.starting}<p class="small">{t('startsAfter')}</p>{/if}
    </div>
    <div class="body">
      <Steps
        steps={[
          ...(once
            ? [{ glyph: 'ask' as const, title: t('asksOnce'), text: t(once === fromWinget ? 'asksOnceText' : 'asksOnceSome'), yours: true }]
            : fromWinget
              ? [{ glyph: 'ask' as const, title: t('mayAskTitle'), text: t(fromWinget > 1 ? 'mayAskEach' : 'mayAskOnce'), yours: true }]
              : []),
          ...direct.filter((c) => c.extra?.window).map(({ name }) => ({ glyph: 'window' as const, title: t('ownInstaller', { x: name }), text: t('ownInstallerText'), yours: true })),
          ...(fromGithub.length ? [{ glyph: 'install' as const, title: t('fromGithub', { L: join(fromGithub.map((c) => c.name)) }), text: t('fromGithubText') }] : []),
          ...(signed.length ? [{ glyph: 'install' as const, title: t('fromMaker', { L: join(signed.map((c) => c.name)) }), text: t('fromMakerText') }] : []),
          ...(skills.length ? [{ glyph: 'ask' as const, title: t('skillRuns'), text: t('skillRunsText') }] : []),
        ]}
      />
      <!-- Arrives later than the rest, so it stands where it moves no button. -->
      {#if text}<p>{text}</p>{/if}
      {#if only}
        <p class="small">{[only.publisher, only.version, about?.license && t('licenseIs', { x: about.license })].filter(Boolean).join(', ')}</p>
        {#if about?.homepage || only.extra}<div><button class="link" onclick={() => bridge.openHomepage(only.id).catch(console.error)}>{t(onGithub(only) ? 'onGithub' : 'homepage')}</button></div>{/if}
      {/if}
      {#if !only}
        <ul class="picks">
          {#each chosen as c (c.id)}
            <li class="pick">
              <Mark id={c.id} name={c.name} size={20} /><span class="clip">{c.name}</span>
              <button class="drop" aria-label={t('deselect', { x: c.name })} onclick={() => market.toggle(c)}><Glyph name="clear" /></button>
            </li>
          {/each}
        </ul>
      {/if}
      <p class="small">{t('terms')}</p>
      <details ontoggle={show}>
        <summary>{t('seeCommands', { n: chosen.length })}<Glyph name="down" /></summary>
        <pre>{chosen.map(command).join('\n')}</pre>
        <button class="button" aria-live="polite" onclick={copyCommands}>{t(copy)}</button>
      </details>
    </div>
  {:else}
    <div class="about">
      <h2 tabindex="-1">{t('install')}</h2>
      <p>{t('installIntro')}</p>
    </div>
    {#if app.settings.installHelp}
      <div class="body">
        <div class="help">
          <h3>{t('helpTitle')}</h3>
          <button class="drop" aria-label={t('helpHide')} data-tip={t('helpHide')} onclick={() => app.set('installHelp', false)}><Glyph name="clear" /></button>
          <Steps
            steps={[
              { glyph: 'install', title: t('helpClick'), text: t('helpClickText'), yours: true },
              { glyph: 'ask', title: t('helpAsk', { b: app.yes }), text: t('helpAskText'), yours: true },
              { glyph: 'done', title: t('helpDone'), text: t('helpDoneText') },
            ]}
          />
          <details ontoggle={show}>
            <summary>{t('helpMore')}<Glyph name="down" /></summary>
            <dl>
              <dt>winget</dt>
              <dd>{t('whatWingetText')}</dd>
              <dt>{t('isSafe')}</dt>
              <dd>{t('isSafeText')}</dd>
            </dl>
          </details>
        </div>
      </div>
    {/if}
  {/if}
</aside>
