<script lang="ts">
  // On or off. The knob can be pressed, or dragged to the other side. It looks
  // as base.css says.
  let {
    checked = $bindable(false),
    onchange,
  }: {
    checked?: boolean;
    onchange?: (box: HTMLInputElement) => void;
  } = $props();

  /** How far the knob goes. */
  const WAY = 20;
  let held = $state<number | null>(null);

  function grab(e: PointerEvent & { currentTarget: HTMLInputElement }) {
    if (e.button !== 0) return;
    const box = e.currentTarget;
    const side = document.documentElement.dir === 'rtl' ? -1 : 1;
    const from = box.checked ? 1 : 0;
    const move = (m: PointerEvent) => {
      const x = m.clientX - e.clientX;
      if (held === null && Math.abs(x) < 3) return;
      if (held === null) box.setPointerCapture(e.pointerId);
      held = Math.min(1, Math.max(0, from + (x * side) / WAY));
    };
    const stop = (u: PointerEvent) => {
      box.removeEventListener('pointermove', move);
      box.removeEventListener('pointerup', stop);
      box.removeEventListener('pointercancel', stop);
      if (held === null) return;
      const on = held > 0.5;
      held = null;
      // The click that ends a drag says nothing. It does not always come.
      const swallow = (c: Event) => (c.preventDefault(), c.stopPropagation());
      box.addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => {
        box.removeEventListener('click', swallow, true);
        if (u.type === 'pointerup' && on !== box.checked) box.click();
      });
    };
    box.addEventListener('pointermove', move);
    box.addEventListener('pointerup', stop);
    box.addEventListener('pointercancel', stop);
  }
</script>

<input type="checkbox" role="switch" class={{ held: held !== null }} style:--on={held ?? undefined} style:--grown={held === null ? undefined : 1} bind:checked onpointerdown={grab} onchange={(e) => onchange?.(e.currentTarget)} />
