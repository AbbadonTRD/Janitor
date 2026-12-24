<script lang="ts" generics="T extends string">
  import { chooseByArrow } from '../lib/radio.ts';

  interface Props {
    label: string;
    value: T;
    options: { value: T; label: string; lang?: string }[];
    pick(value: T): void;
  }
  let { label, value, options, pick }: Props = $props();
</script>

<div class="options" role="radiogroup" tabindex="-1" aria-label={label} onkeydown={chooseByArrow}>
  {#each options as option (option.value)}
    <button
      class="button"
      role="radio"
      lang={option.lang}
      aria-checked={option.value === value}
      tabindex={option.value === value ? 0 : -1}
      onclick={() => pick(option.value)}>{option.label}</button
    >
  {/each}
</div>
