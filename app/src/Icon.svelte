<script lang="ts" module>
  const paths = {
    note: "M3.5 2.5h9v7l-3 4h-6zM9.5 13.5v-4h3M6 5.5h4M6 8h2",
    task: "M2.5 2.5h11v11h-11zM5.5 8l2 2 3.5-4",
    calendar: "M2.5 3.5h11v10h-11zM2.5 6.5h11M5.5 2v3M10.5 2v3",
    flag: "M4 14V2.5h8.5L10.5 6l2 3.5H4",
    link: "M7 9l5-5M8.5 3.5h4v4M12 9.5v3H3.5V4h3",
    close: "M4 4l8 8M12 4l-8 8",
    settings: "M2 5h6M12 5h2M2 11h2M8 11h6M8 5a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4 11a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
    left: "M9.5 4l-4 4 4 4",
    right: "M6.5 4l4 4-4 4",
    update: "M8 2.5v7.5M4.5 7L8 10.5 11.5 7M3 13.5h10",
    trash: "M2.5 4.5h11M6 4.5v-2h4v2M4 4.5l.5 9h7l.5-9",
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
  <path d={paths[name]} />
</svg>

<style>
  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
