<script module lang="ts">
  /** The sun is up between these hours. */
  const [RISE, SET] = [6, 21];
  const STEPS = 24;
  const at = (part: number, r: number) => {
    const turn = Math.PI * (1 - part);
    return [84 + r * Math.cos(turn), 80 - r * Math.sin(turn)].map((n) => Math.round(n * 100) / 100);
  };
  /** The day as the scale of a caliper, bent over the horizon. */
  const lines = Array.from({ length: STEPS + 1 }, (_, i) => {
    const part = i / STEPS;
    return { part, d: `M${at(part, i % 4 ? 68 : 64)}L${at(part, 74)}` };
  });
</script>

<script lang="ts">
  // What a list without tasks shows: how far the day is. It is drawn once, and
  // does not move while somebody looks at it.
  let { hour = new Date().getHours() + new Date().getMinutes() / 60 }: { hour?: number } = $props();
  const night = $derived(hour < RISE || hour >= SET);
  const part = $derived(night ? 0.5 : (hour - RISE) / (SET - RISE));
  // Whole above the horizon, also early and late.
  const [x, y] = $derived(at(0.12 + part * 0.76, 42));
</script>

<svg viewBox="0 0 168 104" width="168" height="104" class={{ night }} aria-hidden="true">
  {#each lines as line (line.part)}<path class={['line', { past: !night && line.part <= part }]} d={line.d} />{/each}
  <circle class="glow" cx={x} cy={y} r="21" />
  {#if night}<path class="body" d="M{x + 4} {y - 13}a13 13 0 1 0 9.500 17.500a10.500 10.500 0 0 1 -9.500 -17.500Z" />
  {:else}<circle class="body" cx={x} cy={y} r="12" />{/if}
  <path class="water" d="M8 80h152" />
  <path class="water shine" d="M{x - 20} 90h40M{x - 9} 100h18" />
</svg>

<style>
  svg {
    fill: none;
    stroke-width: 3;
    stroke-linecap: round;
  }
  /* The day goes the way the text goes. */
  :global([dir='rtl']) svg {
    scale: -1 1;
  }
  .line {
    stroke: var(--text-2);
    stroke-width: 2;
    opacity: 0.35;
  }
  .past {
    stroke: var(--warning);
    opacity: 1;
  }
  .body {
    fill: var(--warning);
  }
  .glow {
    fill: var(--warning);
    opacity: 0.16;
  }
  .water {
    stroke: var(--primary);
  }
  .shine {
    opacity: 0.55;
  }
  .night .body,
  .night .glow {
    fill: var(--primary);
  }
</style>
