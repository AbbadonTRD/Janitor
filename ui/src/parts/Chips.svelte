<script lang="ts">
  /** One of several, each with how many it has. Null as long as nobody knows. */
  interface Props {
    label: string;
    options: { key: string; name: string; count: number | null }[];
    value: string;
    pick(key: string): void;
  }
  let { label, options, value, pick }: Props = $props();
</script>

<div class="filters" role="group" aria-label={label}>
  {#each options as { key, name, count } (key)}
    <button aria-pressed={value === key} onclick={() => pick(key)}>{name}{#if count !== null}{' '}<span class="num">{count}</span>{/if}</button>
  {/each}
</div>
