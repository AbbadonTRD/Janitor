<script lang="ts">
  import { brief } from '../lib/devices.ts';
  import { date, time } from '../lib/format.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const { devices } = app;
  void devices.open();
</script>

<div class="table page">
  <div class="head">
    <div class="bar">
      <h1>{t('devices')}</h1>
      <p class="small clip" aria-live="polite" data-tip={devices.checking ? t('devChecking') : undefined} data-tip-cut>
        {#if devices.checking}{t('devChecking')}
        {:else if devices.list?.length}
          {#if devices.fresh}{t('devNew', { n: devices.fresh })}{:else}{t(devices.unsure ? 'devOpenQuestions' : 'devNothingNewer')}{/if}.
          {#if devices.checkedAt}{t('devCheckedAt', { d: date(devices.checkedAt.slice(0, 10)), t: time(Date.parse(devices.checkedAt)) })}{/if}
        {/if}
      </p>
      {#if devices.list}
        <button class="button" aria-disabled={devices.checking || undefined} onclick={() => devices.check(true)}>{t('checkAgain')}</button>
      {/if}
    </div>
  </div>
  <div class="rows" tabindex="-1">
    {#each devices.list ?? [] as device (device.id)}
      <button class={['entry', { selected: device === devices.shown }]} aria-pressed={device === devices.shown} onclick={() => devices.pick(device.id)}>
        <Glyph name={device.kind} />
        <span class="words">
          <b class="clip">{device.name}</b>
          <span class="small clip">{t('devVersion', { x: device.version })}{#if device.date}, {date(device.date)}{/if}</span>
        </span>
        <span class={device.state === 'new' ? 'fresh' : 'small'}>{t(...brief(device))}</span>
      </button>
    {:else}
      <div class="empty">
        <p aria-live="polite">{t(devices.failed ? 'devFailed' : devices.list ? 'devNone' : 'devLoading')}</p>
        {#if devices.failed}<div class="buttons"><button class="button" onclick={() => devices.open()}>{t('tryAgain')}</button></div>{/if}
      </div>
    {/each}
  </div>
</div>
