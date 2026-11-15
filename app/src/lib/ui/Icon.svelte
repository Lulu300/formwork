<!-- A small line icon in the current text colour, hidden from screen readers: the control
     that holds it carries the label. -->
<script lang="ts" module>
  /** The icons of the app, as SVG paths on a 16 × 16 grid. */
  const PATHS = {
    close: "M4 4l8 8M12 4l-8 8",
    check: "M3.5 8.5l3 3 6-7",
    chevron: "M4.5 6.5l3.5 3.5 3.5-3.5",
    "chevron-right": "M6.5 4.5l3.5 3.5-3.5 3.5",
    plus: "M8 3.5v9M3.5 8h9",
    "arrow-right": "M3 8h10M9 4l4 4-4 4",
    file: "M4 1.5h5.5L13 5v9.5H4zM9.5 1.5V5H13",
    folder: "M1.5 3.5h4.5l1.5 1.5h7v8.5h-13z",
    warn: "M8 1.8L15 14H1zM8 6.5v3.5M8 11.8v.4",
    done: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM5 8.2l2 2 4-4.4",
    info: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM8 7v4.5M8 4.6v.4",
    more: "M3.5 8h.01M8 8h.01M12.5 8h.01",
  } as const;

  /** The name of an icon. */
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  interface Props {
    name: IconName;
    /** Width and height, in pixels. */
    size?: number;
  }

  let { name, size = 16 }: Props = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
  <path d={PATHS[name]} />
</svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
