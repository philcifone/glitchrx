<!-- The Jams heading's mark: a jar of jam with a pulse in it. Drawn for it on
     Lucide's grid (24 px, a 1.75 stroke), as Lucide has only a pill bottle. -->
<script lang="ts">
  let { size = 24, strokeWidth = 1.75 }: { size?: number; strokeWidth?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width={strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <rect x="6" y="2" width="12" height="4" rx="1" />
  <path d="M8.5 6C8.5 8 5 8 5 11.5V19a3 3 0 0 0 3 3h8a3 3 0 0 0 3-3v-7.5C19 8 15.5 8 15.5 6" />
  <path d="M5 15h3.2l1.9-3.8 3 7 1.9-3.2h4" />
</svg>
