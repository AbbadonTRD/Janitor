<script lang="ts">
  import { size } from '../lib/format.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Back from './Back.svelte';
  import Confirm from './Confirm.svelte';

  const { space } = app;
</script>

<div class="about" aria-live="polite">
  {#if space.cleaning}
    <h2 tabindex="-1">{t('cleaning')}</h2>
    <p>{t('cleaningText')}</p>
  {:else if space.cleaned}
    <h2 tabindex="-1">{space.cleaned.files ? t('freed', { g: size(space.cleaned.kb) }) : t('freedNothing')}</h2>
    {#if space.cleaned.kept}<p>{t('kept', { n: space.cleaned.kept })}</p>{/if}
  {:else if space.chosen.length}
    <h2 tabindex="-1">{t('canGo', { g: size(space.kb) })}</h2>
    <p>{t(space.chosen.some((j) => j.id === 'bin') ? 'binHint' : 'spaceHint')}</p>
  {:else}
    <h2 tabindex="-1">{t(space.list?.length ? 'nothingSelected' : 'space')}</h2>
    <p>{t(space.list?.length ? 'junkHint' : 'spaceHint')}</p>
  {/if}
</div>
<div class="do">
  {#if space.error !== null}<p class="notice" role="alert">{t('cleanFailed')} {space.error === 'busy' ? t('startBusy') : ''}</p>{/if}
  {#if space.cleaned && !space.cleaning}
    <Back />
  {:else if space.chosen.length && !space.cleaning}
    <!-- Another choice is another question. -->
    {#key space.chosen}
      <Confirm main label={t('freeUp', { g: size(space.kb) })} question={t('freeUpNow', { g: size(space.kb) })} yes={t('freeUpYes')} go={() => void space.clean()} />
    {/key}
  {/if}
</div>
