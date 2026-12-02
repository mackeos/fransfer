<script lang="ts">
  import type { ServerState } from '../types';

  interface Props {
    state: ServerState;
    withPulse?: boolean;
  }

  let { state, withPulse = true }: Props = $props();

  const tone = $derived(
    state === 'running'
      ? 'bg-ok-400'
      : state === 'starting'
        ? 'bg-warn-400'
        : state === 'error'
          ? 'bg-danger-400'
          : 'bg-mist-600',
  );
</script>

<span class="relative flex h-2 w-2 flex-none">
  {#if state === 'running' && withPulse}
    <span class="absolute inline-flex h-full w-full rounded-full {tone} status-pulse"></span>
  {/if}
  <span class="relative inline-flex h-2 w-2 rounded-full {tone}"></span>
</span>
