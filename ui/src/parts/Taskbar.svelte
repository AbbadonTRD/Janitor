<script lang="ts">
  import Glyph from './Glyph.svelte';
</script>

<!-- Where to look: the bar at the bottom of the screen, and in it the sign that blinks. -->
<div class="taskbar" aria-hidden="true">
  <i></i><i></i><i></i><b><Glyph name="ask" /></b><i></i>
</div>
