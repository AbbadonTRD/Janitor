<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { count, join } from '../lib/format.ts';
  import { glass } from '../lib/glass.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import { command, isSkill, onGithub, SETS } from '../lib/market.ts';
  import { market } from '../lib/market.svelte.ts';
  import { startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { installSteps } from '../lib/steps.ts';
  import { describe } from '../texts/apps.ts';
  import { t } from '../texts/index.svelte.ts';
  import Commands from './Commands.svelte';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';
  import Options from './Options.svelte';
  import Steps from './Steps.svelte';

  let { narrow }: { narrow: boolean } = $props();

  const chosen = $derived(market.chosen);
  const only = $derived(chosen.length === 1 ? chosen[0]! : null);
  const about = $derived(only && market.about?.id === only.id ? market.about.is : null);
  const text = $derived(only ? (only.hit?.text || (about?.text ?? describe(only.id))) : null);
  /** Nothing in them can be started, so there is nothing to install. */
  const usable = $derived(market.usable);
  const parts = $derived(chosen.filter((c) => !usable.includes(c)));

  /** Where the one that is chosen can come from, always in the same order. */
  const ORDER = ['winget', 'scoop', 'choco', 'npm', 'pnpm', 'bun', 'uv', 'pip', 'ps7', 'ps5'];
  const spots = $derived(
    [only, ...(only?.others ?? [])]
      .flatMap((o) => (o ? { value: o.id, key: managerOf(o.id) ? o.id.split(':')[0]! : 'winget' } : []))
      .toSorted((a, b) => ORDER.indexOf(a.key) - ORDER.indexOf(b.key))
      .map(({ value, key }) => ({ value, label: nameOf(key) })),
  );
  const skills = $derived(chosen.filter(isSkill));
  /** Two or more skills stand there as the collection they are. */
  const singles = $derived(skills.length > 1 ? chosen.filter((c) => !isSkill(c)) : chosen);
  const onlySkills = $derived(skills.length === chosen.length);

  $effect(() => {
    market.look(chosen);
    if (only && !only.hit) void market.ask(only.id);
  });
  /** Parts of a chosen collection that need no installation. */
  const there = $derived([
    ...new Set(
      SETS.map(({ ids }) => ids.flatMap((id) => market.apps?.find((a) => a.id === id) ?? []))
        .filter((all) => all.some((a) => a.installed === null) && all.every((a) => a.installed !== null || market.takes(a)))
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
      <h2 tabindex="-1">{only ? only.name : t(onlySkills ? 'skillsSelected' : 'appsSelected', { n: chosen.length })}</h2>
      {#if there.length}<p>{t('alreadyHere', { L: join(there) })}</p>{/if}
    </div>
    <div class="do">
      {#if app.startError !== null}<p class="notice" role="alert">{app.startError === 'noWinget' ? t('noWinget') : t(...startNote(app.startError))}</p>{/if}
      {#if parts.length}<p class="notice" role="status">{only ? t('noProgram') : t('partsLeft', { L: join(parts.map((c) => c.name)) })}</p>{/if}
      <div class="buttons">
        {#if usable.length}<button class="button main" aria-disabled={app.starting || undefined} onclick={() => app.starting || market.install()}>{t(onlySkills ? 'installSkills' : 'installSome', { n: usable.length })}</button>{/if}
        <button class="button" onclick={() => (market.wanted = [])}>{t('clearSelection')}</button>
      </div>
      {#if app.running && !app.starting && usable.length}<p class="small">{t('startsAfter')}</p>{/if}
    </div>
    <div class="body">
      {#if only && spots.length > 1}
        <div class="from">
          <h3>{t('whereFrom')}</h3>
          <Options label={t('whereFrom')} value={only.id} options={spots} pick={(id) => market.from(only, id)} />
        </div>
      {/if}
      <Steps steps={installSteps(usable)} />
      <!-- Arrives later than the rest, so it stands where it moves no button. -->
      {#if text}<p>{text}</p>{/if}
      {#if only}
        {const by = $derived(only.hit && only.publisher ? t('madeBy', { x: only.publisher }) : only.publisher)}
        <p class="small">{[by, only.version, only.hit?.loads && t('loadedTimes', { x: count(only.hit.loads) }), about?.license && t('licenseIs', { x: about.license })].filter(Boolean).join(', ')}</p>
        {#if about?.homepage || only.extra || only.hit}<div><button class="link" onclick={() => bridge.openHomepage(only.id).catch(console.error)}>{t(onGithub(only) ? 'onGithub' : 'homepage')}</button></div>{/if}
      {/if}
      {#if !only}
        <ul class="picks">
          {#each singles as c (c.id)}
            <li class="pick">
              <Mark id={c.id} name={c.name} size={20} /><span class="clip">{c.name}</span>
              <button class="drop" aria-label={t('deselect', { x: c.name })} onclick={() => market.toggle(c)}><Glyph name="clear" /></button>
            </li>
          {/each}
          {#if skills.length > 1}
            <li class="pick">
              <Mark id="Anthropic.ClaudeCode" name="Claude Code" size={20} /><span class="clip">{t('groupSkills')}</span><span class="small">{skills.length}</span>
              <button class="drop" aria-label={t('deselect', { x: t('groupSkills') })} onclick={() => market.set(skills, false)}><Glyph name="clear" /></button>
            </li>
          {/if}
        </ul>
      {/if}
      <p class="small">{t('terms')}</p>
      <Commands count={usable.length} read={async () => (await Promise.all(usable.map((c) => (managerOf(c.id) ? bridge.packageCommand('install', c.id) : command(c))))).filter((line) => line !== null)} />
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
