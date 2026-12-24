<script lang="ts">
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const { report } = app;
  function back() {
    report.aiming = false;
    app.open('report');
  }
  async function take() {
    await report.take();
    app.open('report');
  }
  const key = (e: KeyboardEvent) => e.key === 'Escape' && !app.menu && !e.defaultPrevented && back();
</script>

<svelte:window onkeydown={key} />

<!-- The report steps aside while the person looks for the place. -->
<section id="aim" class="bottom" style:visibility={report.taking ? 'hidden' : undefined} aria-label={t('aim')}>
  <b class="clip">{t('aim')}</b>
  <button class="button" onclick={back}>{t('aimBack')}</button>
  <button class="button main" onclick={take}>{t('aimTake')}</button>
</section>
