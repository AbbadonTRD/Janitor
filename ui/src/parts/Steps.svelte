<script lang="ts">
  import Glyph, { type GlyphName } from './Glyph.svelte';

  /** What happens one after another. `yours`: the person has to do something. */
  let { steps }: { steps: { glyph: GlyphName; title: string; text: string; yours?: boolean }[] } = $props();
</script>

<ol class="steps">
  {#each steps as { glyph, title, text, yours }, i (i)}
    <li class={{ yours }}>
      <Glyph name={glyph} />
      <div><b>{title}</b> <span>{text}</span></div>
    </li>
  {/each}
</ol>
