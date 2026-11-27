<script>
  import { icons } from "../lib/icons.js";

  let { name, size = 20, stroke = 2, class: cls = "" } = $props();
</script>

<svg
  class="ico {cls}"
  viewBox="0 0 24 24"
  width={size}
  height={size}
  fill="none"
  stroke="currentColor"
  stroke-width={stroke}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true">{@html icons[name] || icons.dot}</svg>

<style>
  .ico {
    flex: none;
    display: block;
  }
</style>
