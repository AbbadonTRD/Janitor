<script lang="ts">
  import { ALIGNS } from '../bridge/types.ts';
  import { chooseByArrow } from '../lib/radio.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  const TEXT = { left: 'alignLeft', center: 'alignCenter', right: 'alignRight' } as const;
</script>

<!-- The mark slides to the choice while the columns slide along, see .cell in styles/list.css. -->
<div class="switch" role="radiogroup" tabindex="-1" aria-label={t('align')} style:--choice-at={ALIGNS.indexOf(app.settings.align)} onkeydown={chooseByArrow}>
  {#each ALIGNS as align (align)}
    {const on = $derived(app.settings.align === align)}
    <button role="radio" aria-checked={on} aria-label={t(TEXT[align])} data-tip="{t('align')}: {t(TEXT[align])}" tabindex={on ? 0 : -1} onclick={() => app.set('align', align)}>
      <Glyph name={TEXT[align]} />
    </button>
  {/each}
</div>
