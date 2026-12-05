<script lang="ts">
  import { fly } from 'svelte/transition';
  import { motionDuration } from '../motion';
  import { toasts } from '../toast.svelte';
  import Icon from './Icon.svelte';

  const icons = { success: 'circle-check', error: 'alert', info: 'info' } as const;
  const colors = {
    success: 'text-ok-400',
    error: 'text-danger-400',
    info: 'text-accent-300',
  } as const;
</script>

<div class="pointer-events-none fixed bottom-5 right-5 z-[70] flex w-[340px] flex-col gap-2">
  {#each toasts.items as toast (toast.id)}
    <div
      transition:fly={{ y: motionDuration(200) ? 10 : 0, duration: motionDuration(200) }}
      class="pointer-events-auto flex items-start gap-2.5 rounded-xl border border-white/[0.09] bg-[#17171d]/95 px-3.5 py-3 shadow-[0_16px_40px_rgba(0,0,0,0.5)] backdrop-blur"
    >
      <Icon name={icons[toast.kind]} size={16} class="mt-0.5 {colors[toast.kind]}" />
      <p class="flex-1 text-[0.7812rem] leading-relaxed text-mist-200">{toast.message}</p>
      <button
        class="text-mist-600 transition-colors hover:text-mist-200"
        onclick={() => toasts.dismiss(toast.id)}
        aria-label="Dismiss"
      >
        <Icon name="close" size={13} />
      </button>
    </div>
  {/each}
</div>
