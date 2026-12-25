<script lang="ts">
  import type { Task } from '../lib/api';
  import TaskRow from './TaskRow.svelte';

  let {
    tasks,
    held = null,
    ongrab,
    offset,
  }: {
    tasks: Task[];
    /** The row being dragged. */
    held?: string | null;
    ongrab?: (e: PointerEvent, row: HTMLElement, id: string, index: number) => void;
    offset?: (index: number, id: string) => string | undefined;
  } = $props();

  const LONG = 60;
</script>

<!-- How they glide when the list changes: see List.svelte. -->
<ul class={{ long: tasks.length > LONG, dragging: held }}>
  {#each tasks as task, i (task.id)}
    <li data-flow={task.id} class={{ held: held === task.id }} style:transform={offset?.(i, task.id)}>
      <TaskRow {task} ongrab={ongrab && ((e, row) => ongrab(e, row, task.id, i))} />
    </li>
  {/each}
</ul>

<style>
  /* Rows reach a little past their edges, for the background of the running one. */
  ul {
    margin-inline: calc(-1 * var(--bleed));
  }
  li {
    position: relative;
    contain: layout style;
    height: calc(var(--row) + 1px);
    padding-top: 1px;
    background: linear-gradient(var(--line), var(--line)) center top / calc(100% - 2 * var(--bleed)) 1px no-repeat;
  }
  /* Rows far out of view cost nothing. */
  .long li {
    content-visibility: auto;
    contain-intrinsic-height: calc(var(--row) + 1px);
  }
  .dragging li {
    transition: transform var(--time-open) var(--spring-open);
  }
  /* What is carried is lifted off the page. */
  li::after {
    content: '';
    position: absolute;
    z-index: -1;
    inset: 0;
    border-radius: var(--radius);
    background: var(--floating);
    box-shadow:
      0 0 0 1px var(--ring),
      var(--shadow-3);
    opacity: 0;
    transition: opacity var(--smooth) var(--ease);
  }
  .dragging .held {
    z-index: 2;
    scale: 1.015;
    transition: scale var(--time-press) var(--spring-press);
    content-visibility: visible;
  }
  .held::after {
    opacity: 1;
  }
</style>
