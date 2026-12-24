<script lang="ts">
  // A whole number, shown in the digits of the language and typed in any.
  import { num, readNumber } from '../lib/i18n.svelte';
  import { spring } from '../lib/motion';

  let {
    value,
    min,
    max,
    label,
    width = 80,
    live = false,
    onchange,
  }: {
    value: number;
    min: number;
    max: number;
    label?: string;
    width?: number;
    /** Tell about every digit, not only when the field is left. NaN: not a number that fits. */
    live?: boolean;
    onchange: (n: number) => void;
  } = $props();

  let field: HTMLInputElement;
  let text = $state<string | null>(null);
  const read = (s: string) => {
    const n = readNumber(s);
    return n !== null && n >= min && n <= max ? n : NaN;
  };
  const wrong = $derived(text !== null && Number.isNaN(read(text)));

  function done() {
    const n = text === null ? NaN : read(text);
    text = null;
    if (n !== value && !Number.isNaN(n)) onchange(n);
    // What did not fit goes back to what it was.
    else if (live && Number.isNaN(value)) onchange(min);
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter') return done();
    const by = e.key === 'ArrowUp' ? 1 : e.key === 'ArrowDown' ? -1 : 0;
    if (!by) return;
    e.preventDefault();
    e.stopPropagation();
    const from = text === null ? value : read(text);
    const n = Math.min(max, Math.max(min, (Number.isNaN(from) ? min : from) + by));
    text = num(n);
    // It gives way in the direction of the key, and stops hard at an end.
    if (n !== from) field.animate([{ translate: `0 ${-3 * by}px` }, { translate: '0 0' }], spring('press'));
    if (live) onchange(n);
  }
</script>

<input
  bind:this={field}
  class="field"
  style:width={`${width}px`}
  type="text"
  inputmode="numeric"
  autocomplete="off"
  role="spinbutton"
  aria-label={label}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={Number.isNaN(value) ? undefined : value}
  aria-invalid={wrong}
  value={text ?? (Number.isNaN(value) ? '' : num(value))}
  oninput={(e) => {
    text = e.currentTarget.value;
    if (live) onchange(read(text));
  }}
  onkeydown={key}
  onblur={done}
/>

<style>
  .field {
    flex: none;
    text-align: center;
  }
</style>
