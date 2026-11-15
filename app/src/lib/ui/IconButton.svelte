<!-- A square button that shows only an icon; `label` names it for screen readers and in
     its tooltip. -->
<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";

  import Icon, { type IconName } from "./Icon.svelte";

  interface Props extends HTMLButtonAttributes {
    icon: IconName;
    label: string;
    size?: "small" | "normal";
  }

  let { icon, label, size = "normal", type = "button", ...rest }: Props = $props();
</script>

<button {type} class="icon-button {size}" aria-label={label} title={label} {...rest}>
  <Icon name={icon} size={size === "small" ? 12 : 14} />
</button>

<style>
  .icon-button {
    display: inline-grid;
    flex: none;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--line-in);
    border-radius: 7px;
    background: transparent;
    color: var(--ink);
    cursor: pointer;
  }

  .small {
    width: 20px;
    height: 20px;
    border: 0;
    border-radius: 4px;
    color: var(--muted);
  }

  .icon-button:hover:not(:disabled) {
    border-color: var(--line-hover);
    background: var(--hover);
    color: var(--head);
  }

  .icon-button:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
