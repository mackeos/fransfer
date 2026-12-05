<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { HTMLButtonAttributes } from 'svelte/elements';

  type Variant = 'primary' | 'default' | 'ghost' | 'danger' | 'subtle';
  type Size = 'sm' | 'md' | 'icon';

  interface Props extends HTMLButtonAttributes {
    variant?: Variant;
    size?: Size;
    type?: 'button' | 'submit';
    disabled?: boolean;
    class?: string;
    children: Snippet;
  }

  let {
    variant = 'default',
    size = 'md',
    type = 'button',
    disabled = false,
    class: className = '',
    onclick,
    children,
    ...rest
  }: Props = $props();

  const variants: Record<Variant, string> = {
    primary:
      'bg-accent-400 text-ink-950 font-medium hover:bg-accent-300 shadow-[inset_0_1px_0_rgba(255,255,255,0.18)]',
    default:
      'border border-white/[0.08] bg-white/[0.055] text-mist-100 hover:border-white/[0.12] hover:bg-white/[0.08]',
    ghost: 'text-mist-300 hover:bg-white/[0.05] hover:text-mist-100',
    danger:
      'border border-danger-400/20 bg-danger-400/10 text-danger-400 hover:bg-danger-400/15',
    subtle:
      'border border-accent-400/15 bg-accent-400/10 text-accent-300 hover:bg-accent-400/15',
  };

  const sizes: Record<Size, string> = {
    sm: 'h-8 gap-1.5 rounded-lg px-3 text-[0.75rem]',
    md: 'h-9 gap-2 rounded-[10px] px-3.5 text-[0.8125rem]',
    icon: 'h-8 w-8 rounded-lg',
  };
</script>

<button
  {type}
  {disabled}
  {onclick}
  {...rest}
  class="inline-flex items-center justify-center whitespace-nowrap transition-all duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent-400/50 disabled:pointer-events-none disabled:opacity-40 {variants[variant]} {sizes[size]} {className}"
>
  {@render children()}
</button>
