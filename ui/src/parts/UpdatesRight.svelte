<script lang="ts">
  import { managerOf } from '../lib/managers.ts';
  import { startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const { updates, managers } = app;
  const asking = $derived(updates.checking || managers.checking);
  const chosen = $derived((updates.list ?? []).filter((u) => app.wantsUpdate(u) && !app.changing.has(u.id)));
  /** All through the helper: then it is known for sure. */
  const once = $derived(chosen.every((u) => u.asksOnce));
  /** Packages lie in a folder of the person. Only Chocolatey changes something for everybody. */
  const never = $derived(chosen.every((u) => managerOf(u.id) !== null && !u.asksOnce));
</script>

<div class="about">
  {#if chosen.length}
    <h2 tabindex="-1">{t('updatesSelected', { n: chosen.length })}</h2>
    <p>{never ? t('stepSilentText') : once ? t('stepAskText', { n: 1 }) : t('mayAsk')}</p>
  {:else if updates.list?.length}
    <h2 tabindex="-1">{t('nothingSelected')}</h2>
    <p>{t('updatesHint')}</p>
  {:else}
    <h2 tabindex="-1">{t('updates')}</h2>
    <p>{t(updates.list && !updates.failed && !asking ? 'nothingToDoNow' : updates.failed && !asking ? 'nothingChanged' : 'stepSilentText')}</p>
  {/if}
</div>
<div class="do">
  {#if app.startError !== null}<p class="notice" role="alert">{t('startFailed')} {t(...startNote(app.startError))}</p>{/if}
  {#if chosen.length}
    <div class="buttons">
      <button class="button main" aria-disabled={app.starting || undefined} onclick={() => app.starting || app.update(chosen.map((u) => u.id))}>{t('updateSome', { n: chosen.length })}</button>
    </div>
    <p class="small">{t(app.running && !app.starting ? 'startsAfter' : 'staysOff')}</p>
  {/if}
</div>
