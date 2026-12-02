<script lang="ts">
  let { size = 22 }: { size?: number } = $props();
  const uid = Math.random().toString(36).slice(2, 9);
</script>

<svg width={size} height={size} viewBox="0 0 32 32" fill="none" aria-hidden="true">
  <defs>
    <linearGradient
      id="logo-{uid}"
      x1="4"
      y1="2"
      x2="28"
      y2="30"
      gradientUnits="userSpaceOnUse"
    >
      <stop stop-color="#c4b5fd" />
      <stop offset="0.55" stop-color="#8b5cf6" />
      <stop offset="1" stop-color="#6d28d9" />
    </linearGradient>
  </defs>
  <rect width="32" height="32" rx="9.5" fill="url(#logo-{uid})" />
  <path
    d="M9 12h12M17 8l4 4-4 4"
    stroke="white"
    stroke-width="2.2"
    stroke-linecap="round"
    stroke-linejoin="round"
  />
  <path
    d="M23 20H11M15 16l-4 4 4 4"
    stroke="white"
    stroke-opacity="0.75"
    stroke-width="2.2"
    stroke-linecap="round"
    stroke-linejoin="round"
  />
</svg>
