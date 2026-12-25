<script module lang="ts">
  // Made by scripts/icons.mjs.
  import PATHS from '../assets/icons.json';

  export type IconName = keyof typeof PATHS;
  const FLIPS = new Set<IconName>(['panel', 'forward', 'back', 'undo', 'redo', 'note', 'send', 'subtasks', 'project', 'tag', 'sidebar']);
</script>

<script lang="ts">
  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" class={{ flip: FLIPS.has(name) }}><path d={PATHS[name]} /></svg>

<style>
  svg {
    flex: none;
    display: block;
    fill: currentColor;
  }
</style>
