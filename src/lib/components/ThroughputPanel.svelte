<script lang="ts">
  import { formatBytes } from '../format';
  import { throughput } from '../throughput.svelte';
  import Sparkline from './Sparkline.svelte';

  interface Props {
    serverId?: string | null;
    title?: string;
    subtitle?: string;
    class?: string;
  }

  let {
    serverId = null,
    title = 'Live throughput',
    subtitle = 'Bytes per second, sampled every second.',
    class: className = '',
  }: Props = $props();

  const series = $derived(throughput.series(serverId));
  const inValues = $derived(series.points.map((point) => point.inRate));
  const outValues = $derived(series.points.map((point) => point.outRate));
  const idle = $derived(series.inRate === 0 && series.outRate === 0);
</script>

<section class="overflow-hidden rounded-2xl border border-white/[0.06] bg-white/[0.02] {className}">
  <header class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-b border-white/[0.06] px-5 py-4">
    <div>
      <h3 class="text-[0.75rem] font-medium text-mist-200">{title}</h3>
      <p class="mt-0.5 text-[0.6562rem] text-mist-600">{subtitle}</p>
    </div>
    <div class="flex items-center gap-4 text-[0.625rem] uppercase tracking-[0.1em] text-mist-500">
      <span class="inline-flex items-center gap-1.5">
        <span class="h-1.5 w-1.5 rounded-full bg-accent-400"></span>
        Upload
      </span>
      <span class="inline-flex items-center gap-1.5">
        <span class="h-1.5 w-1.5 rounded-full bg-mist-400"></span>
        Download
      </span>
    </div>
  </header>

  <div class="grid grid-cols-2 divide-x divide-white/[0.06]">
    <div class="min-w-0 px-5 py-4">
      <div class="flex items-baseline justify-between gap-3">
        <span class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Upload</span>
        <span class="font-mono text-[0.625rem] text-mist-600 tabular">
          peak {formatBytes(series.peakIn)}/s
        </span>
      </div>
      <div class="mt-1 font-mono text-[1.125rem] font-medium text-mist-100 tabular">
        {formatBytes(series.inRate)}<span class="ml-0.5 text-[0.625rem] font-normal text-mist-500">/s</span>
      </div>
      <Sparkline values={inValues} color="var(--color-accent-400)" height={42} class="mt-3" />
    </div>

    <div class="min-w-0 px-5 py-4">
      <div class="flex items-baseline justify-between gap-3">
        <span class="text-[0.625rem] uppercase tracking-[0.12em] text-mist-600">Download</span>
        <span class="font-mono text-[0.625rem] text-mist-600 tabular">
          peak {formatBytes(series.peakOut)}/s
        </span>
      </div>
      <div class="mt-1 font-mono text-[1.125rem] font-medium text-mist-100 tabular">
        {formatBytes(series.outRate)}<span class="ml-0.5 text-[0.625rem] font-normal text-mist-500">/s</span>
      </div>
      <Sparkline values={outValues} color="var(--color-mist-400)" height={42} class="mt-3" />
    </div>
  </div>

  {#if idle}
    <div class="border-t border-white/[0.04] px-5 py-2.5 text-[0.625rem] text-mist-600">
      Waiting for traffic. Rates update once a client starts moving files.
    </div>
  {/if}
</section>
