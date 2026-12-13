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
    calendar: "M2.5 3.5h11v10h-11zM2.5 6.5h11M5.5 1.5v3M10.5 1.5v3",
    "arrow-right": "M3 8h10M9 4l4 4-4 4",
    file: "M4 1.5h5.5L13 5v9.5H4zM9.5 1.5V5H13",
    folder: "M1.5 3.5h4.5l1.5 1.5h7v8.5h-13z",
    warn: "M8 1.8L15 14H1zM8 6.5v3.5M8 11.8v.4",
    done: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM5 8.2l2 2 4-4.4",
    info: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM8 7v4.5M8 4.6v.4",
    more: "M3.5 8h.01M8 8h.01M12.5 8h.01",
    link: "M6.5 9.5l3-3M7 5l1.2-1.2a2.6 2.6 0 0 1 3.7 3.7L10.7 8.7M9 11l-1.2 1.2a2.6 2.6 0 0 1-3.7-3.7L5.3 7.3",
    unlink: "M7 5l1.2-1.2a2.6 2.6 0 0 1 3.7 3.7L10.7 8.7M9 11l-1.2 1.2a2.6 2.6 0 0 1-3.7-3.7L5.3 7.3M2.5 2.5l2 2M11.5 11.5l2 2",
    "chevron-left": "M9.5 4.5L6 8l3.5 3.5",
    eye: "M1.5 8s2.5-4.5 6.5-4.5S14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM8 6a2 2 0 1 1 0 4 2 2 0 0 1 0-4z",
    trash: "M2.5 4h11M6 4V2.5h4V4M3.8 4l.7 9.5h7l.7-9.5M6.7 7v4M9.3 7v4",
    pencil: "M10.5 2.5l3 3-8 8h-3v-3z",
    export: "M8 10.5v-8M5 5.5l3-3 3 3M2.5 10.5v3h11v-3",
    import: "M8 2.5v8M5 7.5l3 3 3-3M2.5 10.5v3h11v-3",
    search: "M7 2.5a4.5 4.5 0 1 1 0 9 4.5 4.5 0 0 1 0-9zM10.3 10.3l3.2 3.2",
    globe: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM1.5 8h13M8 1.5c2.2 2 2.2 11 0 13M8 1.5c-2.2 2-2.2 11 0 13",
    form: "M3.5 1.5h9v13h-9zM6 5h4M6 8h4M6 11h2",
    lines: "M3 4h10M3 8h10M3 12h7",
    letter: "M3.5 13.5L8 2.5l4.5 11M5.2 9.5h5.6",
    control: "M1.5 4.5h13v7h-13zM4 8h4",
    property: "M2 2h6l6.5 6.5-5.5 5.5L2.5 7.5zM5.3 5.3h.01",
    text: "M3 3.5h10M8 3.5v9",
    checkbox: "M2.5 2.5h11v11h-11zM5 8l2 2 4-4",
    home: "M2 7.5L8 2.5l6 5M3.5 6.5v7h9v-7M6.5 13.5v-4h3v4",
    pin: "M6 1.5h4l-.5 4 2.5 2.5v1H4v-1l2.5-2.5zM8 9v5.5",
    refresh: "M13 2.5v3.5H9.5M3 13.5V10h3.5M12.6 6A5 5 0 0 0 3.4 6.5M3.4 10a5 5 0 0 0 9.2.5",
    sidebar: "M1.5 2.5h13v11h-13zM5.5 2.5v11",
    building: "M2.5 14.5v-12h7v12M9.5 6.5h4v8M1.5 14.5h13M5 5h2M5 8h2M5 11h2M11.5 9h.01M11.5 11.5h.01",
    failed: "M8 1.5a6.5 6.5 0 1 1 0 13 6.5 6.5 0 0 1 0-13zM5.8 5.8l4.4 4.4M10.2 5.8l-4.4 4.4",
    palette:
      "M8 1.5a6.5 6.5 0 1 0 0 13c1 0 1.3-.8.9-1.6-.5-.9.1-1.9 1.1-1.9h1.6a2.9 2.9 0 0 0 2.9-2.9C14.5 4.3 11.6 1.5 8 1.5zM4.8 7.5h.01M6.5 4.8h.01M9.6 4.8h.01M11.4 7.2h.01",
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
