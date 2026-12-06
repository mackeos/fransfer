<script lang="ts">
  interface Props {
    values: number[];
    color?: string;
    height?: number;
    fill?: boolean;
    strokeWidth?: number;
    class?: string;
  }

  let {
    values,
    color = 'var(--color-accent-400)',
    height = 36,
    fill = true,
    strokeWidth = 1.6,
    class: className = '',
  }: Props = $props();

  const uid = $props.id();

  const path = $derived.by(() => {
    const points = values.length > 0 ? values : [0];
    const max = Math.max(1, ...points);
    const step = points.length > 1 ? 100 / (points.length - 1) : 100;
    return points
      .map((value, index) => {
        const x = index * step;
        const y = 30 - (Math.max(0, value) / max) * 26;
        return `${index === 0 ? 'M' : 'L'}${x.toFixed(2)},${y.toFixed(2)}`;
      })
      .join(' ');
  });

  const area = $derived(`${path} L100,32 L0,32 Z`);
</script>

<svg
  viewBox="0 0 100 32"
  preserveAspectRatio="none"
  style="height: {height}px"
  class="block w-full {className}"
  aria-hidden="true"
>
  <defs>
    <linearGradient id="spark-{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color={color} stop-opacity="0.3" />
      <stop offset="100%" stop-color={color} stop-opacity="0" />
    </linearGradient>
  </defs>
  {#if fill}
    <path d={area} fill="url(#spark-{uid})" />
  {/if}
  <path
    d={path}
    fill="none"
    stroke={color}
    stroke-width={strokeWidth}
    stroke-linecap="round"
    stroke-linejoin="round"
    vector-effect="non-scaling-stroke"
  />
</svg>
