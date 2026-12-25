<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { body, remembered, technical } from '../lib/report.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const { report } = app;
  let details = $state('');
  let collecting = $state(false);
  const written = $derived(body(report.text, null, details));

  /** Without a list there is no page to write on. What is known is shown first, or GitHub takes the words. */
  async function begin() {
    if (collecting) return;
    collecting = true;
    report.text = 'Janitor did not start.';
    report.info = await bridge.reportInfo().catch(() => null);
    details = technical(report.info, '', null, remembered());
    if (!report.sends) await open();
    collecting = false;
  }
  const open = () => report.open('', () => details);
</script>

<div class="failed report">
  <p role="alert">{t('failed')}</p>
  {#if report.number}
    <p role="status">{t('reportArrived')}. {t('reportNumber', { x: report.number })}</p>
  {:else}
    {#if report.trouble}<p role="alert">{t(report.trouble)}</p>{/if}
    {#if report.sends && details}
      <pre>{written.text}{written.rest}</pre>
      <div class="buttons">
        <button class="button main" aria-disabled={report.busy || undefined} onclick={() => report.send(details)}>{t(report.sending ? 'reportSending' : 'reportSend')}</button>
        <button class="button" aria-disabled={report.busy || undefined} onclick={open}>{t('reportInPublic')}</button>
      </div>
      <p class="small">{t('reportPrivate')}</p>
    {:else}
      <button class="button" aria-disabled={collecting || undefined} onclick={begin}>{t('reportThis')}</button>
    {/if}
  {/if}
</div>
