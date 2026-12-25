<script lang="ts">
  import { app } from '../lib/state.svelte.ts';
  import { view } from '../lib/view.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const { report } = app;
  const details = () => (report.details ? view.details : null);
  const open = () => void report.open(t('pasteHere'), details);

  function done() {
    report.clear();
    app.open('programs');
  }
</script>

<div class="about" aria-live="polite">
  {#if report.whole}
    <h2 tabindex="-1">{t('cropTitle')}</h2>
    <p>{t('cropHint')}</p>
  {:else if report.opened}
    <h2 tabindex="-1">{t('reportOpened')}</h2>
    <p>{t('reportOpenedText')}</p>
    {#if report.picture}<p>{t(report.copied ? 'pastePicture' : 'pictureNotCopied')}</p>{/if}
  {:else if report.number}
    <h2 tabindex="-1">{t('reportArrived')}</h2>
    <p>{t('reportNumber', { x: report.number })}</p>
  {:else if report.text.trim()}
    <h2 tabindex="-1">{t('reportReady')}</h2>
    {#if !report.known}
      <p>{t('detailsLoading')}</p>
    {:else if report.sends}
      <p>{t('reportAll')}</p>
    {:else}
      <p>{t('reportReadyText')}</p>
      <p>{t('reportPublic')}</p>
    {/if}
  {:else}
    <h2 tabindex="-1">{t('reportEmpty')}</h2>
    <p>{t('reportEmptyText')}</p>
  {/if}
</div>
<div class="do">
  {#if report.whole}
    <div class="buttons">
      <button class="button main" onclick={() => report.use(true)}>{t('cropUse')}</button>
      <button class="button" onclick={() => report.use(false)}>{t('cropWhole')}</button>
    </div>
    <button class="back" onclick={() => (report.whole = null)}><Glyph name="back" />{t('aimBack')}</button>
  {:else if report.opened}
    <div class="buttons">
      <button class="button main" onclick={done}>{t('introDone')}</button>
      {#if report.picture}
        <button class="button" onclick={() => report.copyPicture()}>{t('copyAgain')}</button>
      {/if}
    </div>
    <!-- Only for when the first way did not work. -->
    {#if report.picture}<button class="link other" onclick={() => report.showPicture()}>{t('showFile')}</button>{/if}
    <button class="link other" aria-disabled={report.busy || undefined} onclick={open}>{t('openAgain')}</button>
  {:else if report.number}
    <div class="buttons"><button class="button main" onclick={done}>{t('introDone')}</button></div>
  {:else if report.text.trim() && report.known}
    {#if report.trouble && report.trouble !== 'pictureFailed'}<p class="notice" role="alert">{t(report.trouble)}</p>{/if}
    {#if report.sends}
      <div class="buttons">
        <button class="button main" aria-disabled={report.busy || undefined} onclick={() => report.send(details())}>{t(report.sending ? 'reportSending' : 'reportSend')}</button>
      </div>
      <p class="small">{t('reportPrivate')}</p>
    {/if}
    <div class="buttons">
      <button class={['button', !report.sends && 'main']} aria-disabled={report.busy || undefined} onclick={open}>{t(report.sends ? 'reportInPublic' : 'openGitHub')}</button>
      <button class="button" onclick={() => report.copyText(details())}>{t('copyReport')}</button>
    </div>
    <p class="small" role="status">{report.textCopied ? t('reportCopied') : ''}</p>
  {/if}
</div>
