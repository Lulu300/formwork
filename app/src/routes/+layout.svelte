<!-- Global look of the window: the tokens and themes, the fonts, the element defaults and
     the responsive layer (SPEC §14). -->
<script lang="ts">
  import "$lib/styles/tokens.css";
  import "$lib/styles/fonts.css";
  import "$lib/styles/base.css";
  import "$lib/styles/layout.css";

  let { children } = $props();
</script>

{@render children()}
