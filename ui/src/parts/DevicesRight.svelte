<script lang="ts">
  import { isWorthOpening, say, WHO } from '../lib/devices.ts';
  import { date } from '../lib/format.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const { devices } = app;
  const KIND = { graphics: 'devGraphics', chipset: 'devChipset', network: 'devNetwork', sound: 'devSound' } as const;
  const device = $derived(devices.shown);
  const leads = $derived(device !== null && isWorthOpening(device));
</script>

{#if device}
  <div class="about" aria-live="polite">
    <h2 tabindex="-1">{device.name}</h2>
    <p>{t(...say(device))}</p>
    <p class="small">{[t(KIND[device.kind]), t('devVersion', { x: device.version }), date(device.date)].filter(Boolean).join(', ')}</p>
  </div>
{:else}
  <div class="about">
    <h2 tabindex="-1">{t('devices')}</h2>
    <p>{t(devices.list || devices.failed ? 'nothingToDoNow' : 'devLoading')}</p>
  </div>
{/if}
{#if leads || devices.checkFailed || devices.notOpened}
  <div class="do">
    {#if devices.checkFailed}<p class="notice" role="alert">{t('devCheckFailed')}</p>{/if}
    {#if devices.notOpened}<p class="notice" role="alert">{t('devOpenFailed', { b: WHO[devices.notOpened] })}</p>{/if}
    {#if device && leads}
      <div class="buttons">
        <button class="button main" aria-label={t('devOpenFor', { b: WHO[device.opens], x: device.name })} onclick={() => devices.show(device.opens)}>{t('devOpen', { b: WHO[device.opens] })}</button>
      </div>
    {/if}
  </div>
{/if}
{#if leads}<div class="body"><p class="small">{t('devNoInstall')}</p></div>{/if}
