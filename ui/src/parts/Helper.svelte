<script lang="ts">
  import { t } from '../texts/index.svelte.ts';
  import key from './helper.svg';
</script>

<!-- The helper looks the same everywhere: the key and its name. -->
<div class="helper">
  <img src={key} alt="" />
  <b>{t('helper')}</b>
</div>
