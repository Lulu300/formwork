<!-- A radio button drawn as a card with a picture above its label, e.g. the theme cards.
     Cards with the same `name` form one group: the arrow keys move between them. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    name: string;
    checked: boolean;
    onselect: () => void;
    disabled?: boolean;
    /** The picture above the label. */
    picture?: Snippet;
    children: Snippet;
  }

  let { name, checked, onselect, disabled = false, picture, children }: Props = $props();
</script>

<label class="card" class:checked class:disabled>
  {#if picture}<span class="picture">{@render picture()}</span>{/if}
  <span class="label">
    <input type="radio" {name} {checked} {disabled} onchange={onselect} />
    {@render children()}
  </span>
</label>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: var(--theme-card-w, 150px);
    padding: 8px 8px 10px;
    border-radius: var(--radius-card);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    cursor: pointer;
  }

  .card:hover {
    background: var(--hover);
  }

  .checked,
  .checked:hover {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .disabled {
    opacity: 0.45;
    cursor: default;
  }

  .picture {
    display: block;
    height: var(--theme-card-h, 78px);
    overflow: hidden;
    border-radius: var(--radius-sm);
  }

  .label {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--head);
    font-size: 13px;
    font-weight: 500;
  }
</style>
