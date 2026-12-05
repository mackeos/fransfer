<script lang="ts">
  import { PERMISSIONS } from '../types';
  import Toggle from './Toggle.svelte';

  interface Props {
    value?: number;
  }

  let { value = $bindable(0) }: Props = $props();

  function toggle(bit: number, checked: boolean) {
    value = checked ? value | bit : value & ~bit;
  }
</script>

<div class="grid grid-cols-2 gap-x-5 gap-y-3 rounded-xl border border-white/[0.06] bg-white/[0.02] p-3.5">
  {#each PERMISSIONS as permission (permission.bit)}
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0">
        <div class="text-[0.75rem] text-mist-200">{permission.label}</div>
        <div class="mt-0.5 text-[0.6562rem] leading-snug text-mist-600">{permission.hint}</div>
      </div>
      <div class="mt-0.5">
        <Toggle
          checked={(value & permission.bit) !== 0}
          label={permission.label}
          onchange={(checked) => toggle(permission.bit, checked)}
        />
      </div>
    </div>
  {/each}
</div>
