<!-- A turning circle for work in progress; `label` is read by screen readers. -->
<script lang="ts">
  interface Props {
    label: string;
    size?: "normal" | "large";
  }

  let { label, size = "normal" }: Props = $props();
</script>

<span class="spinner" class:large={size === "large"} role="img" aria-label={label}></span>

<style>
  .spinner {
    display: inline-block;
    flex: none;
    width: 18px;
    height: 18px;
    border: 2px solid var(--jade-soft);
    border-top-color: var(--jade);
    border-radius: 50%;
    animation: spin 0.9s linear infinite;
  }

  .large {
    width: 28px;
    height: 28px;
    border-width: 3px;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spinner {
      animation-duration: 2.4s;
    }
  }
</style>
