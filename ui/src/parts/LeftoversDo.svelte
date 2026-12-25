<script lang="ts">
  import { startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Helper from './Helper.svelte';

  const { left } = app;
</script>

<!-- The one button for what is chosen in the list above it. -->
{#if left.clearing && app.outside.asks}
  <Helper />
  <p><b>{t('consent', { b: app.yes })}</b></p>
  <p>{t('asksHelper')}</p>
  {#if app.answerFailed}<p class="notice" role="alert">{t('questionHidden')}</p>{/if}
  <div class="buttons"><button class="button main" onclick={() => app.answer('showQuestion')}>{t('showQuestion')}</button></div>
{:else if left.clearing}
  <p>{t('leftClearing')}</p>
{:else}
  {#if left.error !== null}<p class="notice" role="alert">{t('leftNotCleared')} {t(...startNote(left.error))}</p>{/if}
  {#if left.chosen.length}
    <p class="small">{t(left.asks ? 'leftClearAsks' : 'leftClearText')}</p>
    <div class="buttons">
      <button class="button main" aria-disabled={app.running || undefined} data-tip={app.running ? t('locked') : undefined} onclick={() => app.running || void left.clear()}>{t('leftClear', { n: left.chosen.length })}</button>
    </div>
  {/if}
{/if}
