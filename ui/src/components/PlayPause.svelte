<script lang="ts">
  // A triangle in two halves, which become the two bars of a pause.
  let { playing, size = 24 }: { playing: boolean; size?: number } = $props();
</script>

<span class={{ playing }} style:width={`${size}px`} style:height={`${size}px`} aria-hidden="true"></span>

<style>
  span {
    position: relative;
    flex: none;
    display: block;
  }
  span::before,
  span::after {
    content: '';
    position: absolute;
    inset: 0;
    background: currentColor;
    transition: clip-path var(--time-open) var(--spring-open);
  }
  span::before {
    clip-path: polygon(33% 20.8%, 55% 34.8%, 55% 65.2%, 33% 79.2%);
  }
  /* A hair over the first half, so that no line shows between them. */
  span::after {
    clip-path: polygon(54% 34.2%, 79% 50%, 79% 50%, 54% 65.8%);
  }
  .playing::before {
    clip-path: polygon(27% 21%, 42% 21%, 42% 79%, 27% 79%);
  }
  .playing::after {
    clip-path: polygon(58% 21%, 73% 21%, 73% 79%, 58% 79%);
  }
</style>
