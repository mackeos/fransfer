<script lang="ts">
  interface Props {
    checked?: boolean;
    disabled?: boolean;
    label?: string;
    onchange?: (value: boolean) => void;
  }

  let { checked = $bindable(false), disabled = false, label = '', onchange }: Props = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label || 'toggle'}
  {disabled}
  class="relative inline-flex h-5 w-9 flex-none items-center rounded-full transition-colors duration-200 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent-400/50 disabled:opacity-40 {checked
    ? 'bg-accent-400'
    : 'bg-white/[0.12] hover:bg-white/[0.18]'}"
  onclick={() => {
    checked = !checked;
    onchange?.(checked);
  }}
>
  <span
    class="inline-block h-3.5 w-3.5 translate-x-[3px] rounded-full bg-white shadow-sm transition-transform duration-200 {checked
      ? 'translate-x-[19px]'
      : ''}"
  ></span>
</button>
