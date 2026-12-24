<script lang="ts">
  import type { Program } from '../bridge/types.ts';
  import { date, size } from '../lib/format.ts';
  import { drive } from '../lib/list.ts';
  import { t } from '../texts/index.svelte.ts';
  import Picture from './Picture.svelte';

  interface Props {
    program: Program;
    /** KB while it runs. */
    memory?: number;
    selected: boolean;
    /** The one row Tab stops at. */
    current: boolean;
    flash: boolean;
    /** The selection cannot change right now. */
    locked: boolean;
    pick(id: string): void;
    enter(id: string): void;
  }
  let { program: p, memory, selected, current, flash, locked, pick, enter }: Props = $props();

  const missing = $derived(p.removal === 'driveMissing');
  const tip = $derived(t(`${p.removal}Tip`, { x: drive(p) }));

  function click(e: MouseEvent) {
    if (missing || locked) e.preventDefault();
    else pick(p.id);
  }
</script>

<label class={['line', { selected, missing, flash, locked }]} data-id={p.id}>
  <span class="who">
    <input
      type="checkbox"
      checked={selected}
      tabindex={current ? 0 : -1}
      aria-disabled={missing || locked || undefined}
      data-tip={locked ? t('taken') : missing ? tip : undefined}
      onclick={click}
      onfocus={() => enter(p.id)}
    />
    <Picture program={p} />
    <b class="clip" data-tip={p.name} data-tip-cut>{p.name}</b>
    {#if memory !== undefined}<span class="ram small num" data-tip={t('ramTip')}>{t('ram', { g: size(memory) })}</span>{/if}
  </span>
  <span class="cell"><span class="clip num small">{p.version ?? ''}</span></span>
  <span class="cell"><span class={['clip num', { small: p.sizeKb === null }]}>{size(p.sizeKb)}</span></span>
  <span class="cell"><span class="clip num small">{date(p.installed)}</span></span>
  <span class="cell"><span class="clip small" data-tip={tip}>{t(p.removal)}</span></span>
</label>
