<!-- The cover of a built-in theme: a sketch of its first page on white paper, from what
     sets it apart (a cover band, a navigation bar, notes in the margin…). Formwork renders
     no preview of a built-in theme, so the sketch stands for it. -->
<script lang="ts">
  interface Props {
    /** The theme id, e.g. `report`. */
    id: string;
    /** The theme name, for screen readers. */
    name: string;
  }

  let { id, name }: Props = $props();

  /** Body text lines: their top and their width, in a 100-wide page. */
  const lines = (from: number, count: number, x = 12, width = 76) =>
    Array.from({ length: count }, (_, n) => ({ x, y: from + n * 5.5, w: n % 4 === 3 ? width * 0.6 : width }));
</script>

<svg class="cover" viewBox="0 0 100 141" role="img" aria-label={name}>
  <rect width="100" height="141" class="paper" />
  <!-- Pages without a band start lower, under the chip the picker puts on the cover. -->
  <g transform={id === "report" || id === "docs" ? undefined : "translate(0 10)"}>
  {#if id === "report"}
    <rect width="100" height="58" fill="#5E3A8C" />
    <rect x="12" y="24" width="56" height="5" rx="1" fill="#fff" />
    <rect x="12" y="33" width="38" height="2.5" rx="1" fill="#C9B8E0" />
    {#each lines(72, 9) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {:else if id === "docs"}
    <rect width="100" height="9" fill="#3D4BB8" />
    <rect x="8" y="16" width="20" height="40" rx="1.5" fill="#EFE7F7" />
    <rect x="34" y="17" width="44" height="4.5" rx="1" class="head" />
    {#each lines(28, 16, 34, 56) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {:else if id === "article"}
    <rect x="22" y="16" width="56" height="4.5" rx="1" class="head" />
    <rect x="34" y="25" width="32" height="2" rx="1" class="soft" />
    <rect x="18" y="33" width="64" height="12" rx="1" fill="#F2F2F2" />
    {#each lines(52, 14) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {:else if id === "memo"}
    <rect x="12" y="14" width="40" height="5" rx="1" class="head" />
    {#each [24, 29, 34] as y (y)}
      <rect x="12" y={y} width="14" height="2" rx="1" class="soft" /><rect x="30" y={y} width="30" height="2" rx="1" class="text" />
    {/each}
    <rect x="12" y="41" width="76" height="0.8" fill="#B8862B" />
    {#each lines(48, 14) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {:else if id === "spec"}
    <rect x="12" y="14" width="48" height="5" rx="1" class="head" />
    {#each [26, 31, 36, 41] as y (y)}
      <rect x="12" y={y} width="76" height="5" fill="none" stroke="#C9C6D6" stroke-width="0.5" />
      <rect x="14" y={y + 1.5} width="16" height="2" rx="1" class="soft" /><rect x="34" y={y + 1.5} width="40" height="2" rx="1" class="text" />
    {/each}
    {#each lines(54, 13) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {:else if id === "handout"}
    <rect x="12" y="14" width="44" height="5" rx="1" class="head" />
    {#each lines(26, 18, 12, 54) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
    {#each [30, 52, 78] as y (y)}
      <rect x="72" y={y} width="16" height="1.6" rx="0.8" class="soft" /><rect x="72" y={y + 3.5} width="12" height="1.6" rx="0.8" class="soft" />
    {/each}
  {:else}
    <rect x="12" y="14" width="46" height="5" rx="1" class="head" />
    <rect x="12" y="24" width="18" height="2" rx="1" class="link" />
    {#each lines(32, 18) as line (line.y)}<rect x={line.x} y={line.y} width={line.w} height="2" rx="1" class="text" />{/each}
  {/if}
  </g>
  <rect width="100" height="141" class="dim" />
</svg>

<style>
  .cover {
    display: block;
    width: 100%;
    border-radius: 3px;
    box-shadow: 0 0 0 1px var(--paper-edge);
  }

  .dim {
    fill: var(--paper-dim);
    pointer-events: none;
  }

  .paper {
    fill: var(--paper);
  }

  .head {
    fill: #2B3440;
  }

  .text {
    fill: #D4D4D4;
  }

  .soft {
    fill: #A9B0BA;
  }

  .link {
    fill: #2E9C8A;
  }
</style>
