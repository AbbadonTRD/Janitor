<script lang="ts">
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  let { count }: { count: number } = $props();
  let input: HTMLInputElement;

  export function focus() {
    input.focus();
  }
  function clear() {
    app.query = '';
    input.focus();
  }
</script>

<div class="search">
  <input
    type="search"
    autocomplete="off"
    spellcheck="false"
    placeholder={t('searchHint')}
    aria-label={t('searchLabel')}
    bind:this={input}
    bind:value={app.query}
    onkeydown={(e) => e.key === 'Escape' && (app.query = '')}
  />
  {#if app.query}
    <span class="small num" aria-live="polite">{t('matches', { n: count })}</span>
    <button aria-label={t('clearSearch')} onclick={clear}><Glyph name="clear" /></button>
  {/if}
</div>
