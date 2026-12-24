<script lang="ts">
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';
</script>

<!-- Quiet way out of a result. Going on with anything else closes it as well. -->
<button class="back" onclick={() => app.close()}><Glyph name="back" /><i>{t('back')}</i></button>
