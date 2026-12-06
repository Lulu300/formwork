<!-- A search field: a magnifier in the field, and `label` for screen readers and as the
     placeholder. It fills the width its parent gives it. -->
<script lang="ts">
  import Icon from "./Icon.svelte";

  interface Props {
    value: string;
    label: string;
  }

  let { value = $bindable(), label }: Props = $props();
</script>

<label class="search">
  <span class="sr-only">{label}</span>
  <Icon name="search" size={14} />
  <input type="search" bind:value placeholder={label} />
</label>

<style>
  .search {
    position: relative;
    display: flex;
    align-items: center;
    color: var(--muted);
  }

  .search :global(svg) {
    position: absolute;
    left: 10px;
  }

  .search input {
    padding-left: 30px;
  }
</style>
