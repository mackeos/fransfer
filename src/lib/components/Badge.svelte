<script lang="ts">
  import type { Snippet } from 'svelte';

  type Tone = 'neutral' | 'accent' | 'ok' | 'warn' | 'danger';

  interface Props {
    tone?: Tone;
    class?: string;
    children: Snippet;
  }

  let { tone = 'neutral', class: className = '', children }: Props = $props();

  const tones: Record<Tone, string> = {
    neutral: 'border-white/[0.07] bg-white/[0.04] text-mist-300',
    accent: 'border-accent-400/20 bg-accent-400/10 text-accent-300',
    ok: 'border-ok-400/20 bg-ok-400/10 text-ok-400',
    warn: 'border-warn-400/20 bg-warn-400/10 text-warn-400',
    danger: 'border-danger-400/20 bg-danger-400/10 text-danger-400',
  };
</script>

<span
  class="inline-flex items-center gap-1 rounded-md border px-1.5 py-[3px] text-[0.625rem] font-medium uppercase leading-none tracking-[0.1em] {tones[tone]} {className}"
>
  {@render children()}
</span>
