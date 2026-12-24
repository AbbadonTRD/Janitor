<script lang="ts">
  import { tick } from 'svelte';
  import { t } from '../texts/index.svelte.ts';

  interface Props {
    /** On the button that leads to the question. */
    label: string;
    question: string;
    yes: string;
    /** The button is the main thing to do here. */
    main?: boolean;
    /** Nothing can be started right now. */
    busy?: boolean;
    go(): void;
  }
  let { label, question, yes, main = false, busy = false, go }: Props = $props();

  const id = $props.id();
  let asking = $state(false);
  let first = $state<HTMLElement>();
  let no = $state<HTMLElement>();

  async function ask() {
    if (busy) return;
    asking = true;
    await tick();
    no?.focus();
  }
  async function cancel() {
    asking = false;
    await tick();
    first?.focus();
  }
  function agree(e: MouseEvent) {
    // The second half of a double click is no answer to a question that just came up.
    if (e.detail > 1 || busy) return;
    asking = false;
    go();
  }
  function escape(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !asking || e.defaultPrevented) return;
    e.preventDefault();
    void cancel();
  }
  /** A key that is held down must not answer the question as well. */
  const once = (e: KeyboardEvent) => e.repeat && e.key === 'Enter' && e.preventDefault();
</script>

<svelte:window onkeydown={escape} />

{#if asking}
  <div role="group" aria-labelledby={id}>
    <p {id}><b>{question}</b></p>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="buttons" onkeydown={once}>
      <button class="button main" onclick={agree}>{yes}</button>
      <button class="button" bind:this={no} onclick={cancel}>{t('cancel')}</button>
    </div>
  </div>
{:else}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="buttons" onkeydown={once}>
    <button class={['button', { main }]} bind:this={first} aria-disabled={busy || undefined} onclick={ask}>{label}</button>
  </div>
{/if}
