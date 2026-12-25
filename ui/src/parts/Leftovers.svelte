<script lang="ts">
  import type { Leftover } from '../bridge/types.ts';
  import { AI_NAMES } from '../lib/ai.ts';
  import { join, size } from '../lib/format.ts';
  import { reasons, short } from '../lib/leftovers.svelte.ts';
  import { note } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const { left } = app;
  const GROUPS = [
    ['sure', 'leftSure', 'leftSureHint'],
    ['settings', 'leftSettings', 'leftSettingsHint'],
    ['unclear', 'leftUnclear', 'leftUnclearHint'],
  ] as const;
  const KIND = { key: 'leftKey', autostart: 'leftAutostart', shortcut: 'leftShortcut', entry: 'leftEntry' } as const;
  const groups = $derived(GROUPS.map(([group, title, hint]) => ({ group, title, hint, finds: left.group(group) })).filter((g) => g.finds.length));
  const untouched = $derived(left.group('untouched'));
  const service = $derived(app.settings.ai?.service);
  const x = $derived(service ? AI_NAMES[service] : '');
  const locked = $derived(app.running || left.clearing);
</script>

{#snippet words(find: Leftover)}
  <b>{short(find.path)}</b>
  <span class="small num">{find.kind in KIND ? t(KIND[find.kind as keyof typeof KIND]) : size(find.kb)}</span>
  <span class="small below">{reasons(find).map((r) => t(...r)).join(' ')}</span>
  <span class="small below way" data-tip={find.path}>{find.path}</span>
  {#if left.said.has(find.mark)}<span class="below said"><b>{t('leftSaid', { x })}</b> {left.said.get(find.mark)}</span>{/if}
{/snippet}

<div class="left" aria-live="polite" aria-busy={left.clearing || undefined}>
  {#if left.cleared}
    <h3>{left.cleared.n ? t('leftCleared', { n: left.cleared.n }) : t('leftNotCleared')}</h3>
    {#if left.cleared.n}<p>{t('leftClearedText')}</p>{/if}
    {#if left.cleared.stayed.length}
      <p>{t('leftStayed', { n: left.cleared.stayed.length })}</p>
      <ul>
        {#each left.cleared.stayed as { path, note: why } (path)}
          <li class="find-row bare"><b>{short(path)}</b><span class="small below">{t(...note(why))}</span></li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if left.failed}
    <p>{t('leftFailed')}</p>
    <button class="link" onclick={() => left.load()}>{t('tryAgain')}</button>
  {:else if !left.found}
    <p>{t('leftLooking')}</p>
  {:else}
    {#if left.found.restart.length}<p>{t('leftRestart', { L: join(left.found.restart) })}</p>{/if}
    {#if left.found.finds.length}
      <h3>{t('leftTitle')}</h3>
      {#each groups as { group, title, hint, finds } (group)}
        <div role="group" aria-label={t(title)}>
          <p class="group-name"><b>{t(title)}</b><span class="small">{t(hint)}</span></p>
          {#each finds as find (find.mark)}
            <label class={['find-row', { locked }]}>
              <input type="checkbox" checked={left.wants(find)} aria-disabled={locked || undefined} onclick={(e) => (locked ? e.preventDefault() : left.toggle(find))} />
              {@render words(find)}
            </label>
          {/each}
          {#if group === 'unclear'}
            <div class="ask" aria-live="polite">
              {#if left.said.size}<p class="small">{t('leftAskNote')}</p>{/if}
              {#if !service}
                <p class="small">{t('leftAskNone')} <button class="link" onclick={() => app.open('settings')}>{t('leftAskChoose')}</button></p>
              {:else if left.asking}
                <p class="small">{t('leftAsking', { x })}{#if service === 'ollama'}{' '}<span>{t('leftAskingHere')}</span>{/if}</p>
              {:else}
                {#if left.trouble}<p class="notice">{t(left.trouble, { x })}</p>{/if}
                {#if left.unexplained.length}<button class="link" data-tip={t('aiSent', { x })} onclick={() => left.ask()}>{t('leftAsk', { x })}</button>{/if}
              {/if}
            </div>
          {/if}
        </div>
      {/each}
      {#if untouched.length}
        <details>
          <summary>{t('leftUntouched', { n: untouched.length })}<Glyph name="down" /></summary>
          <ul>{#each untouched as find (find.mark)}<li class="find-row bare">{@render words(find)}</li>{/each}</ul>
        </details>
      {/if}
    {:else if !left.found.restart.length && !left.cleared}
      <p>{t('leftNone')}</p>
    {/if}
  {/if}
</div>
