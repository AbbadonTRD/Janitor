<script lang="ts">
  import { app } from '../lib/state.svelte.ts';
  import { view } from '../lib/view.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Crop from './Crop.svelte';

  const { report } = app;
  void report.load();
  report.crashed = false;
</script>

{#if report.whole}
  <Crop picture={report.whole} />
{:else}
  <div class="settings report">
    <h1>{t('report')}</h1>
    <p>{t('reportHint')}</p>

    <h2><label for="what">{t('reportWhat')}</label></h2>
    <p id="what-hint">{t('reportWhatHint')}</p>
    <textarea id="what" aria-describedby="what-hint" maxlength="4000" bind:value={report.text} oninput={() => report.touch()}></textarea>

    <h2>{t('reportPicture')}</h2>
    <p>{t(report.picture ? 'reportPictureHere' : 'reportPictureHint')}</p>
    {#if report.picture}<img src={report.picture.url} alt={t('reportPicture')} />{/if}
    <div class="buttons">
      <button class="button" onclick={() => ((report.aiming = true), app.goOn(true))}>{t(report.picture ? 'otherPicture' : 'addPicture')}</button>
      {#if report.picture}<button class="button" onclick={() => ((report.picture = null), report.touch())}>{t('dropPicture')}</button>{/if}
    </div>
    {#if report.trouble === 'pictureFailed'}<p class="notice" role="alert">{t('pictureFailed')}</p>{/if}

    {#if report.sends}
      <h2><label for="contact">{t('reportContact')}</label></h2>
      <p id="contact-hint">{t('reportContactHint')}</p>
      <!-- The browser inside Janitor must not remember it either. -->
      <input id="contact" type="text" aria-describedby="contact-hint" maxlength="120" autocomplete="off" spellcheck="false" bind:value={report.contact} />
    {/if}

    <h2>{t('reportDetails')}</h2>
    <p>{t('reportDetailsHint')}</p>
    <label class="along"><input type="checkbox" bind:checked={report.details} onchange={() => report.touch()} />{t('sendDetails')}</label>
    {#if report.details}
      {#if report.info}<pre>{view.details}</pre>{:else}<p class="small">{t('detailsLoading')}</p>{/if}
    {/if}
  </div>
{/if}
