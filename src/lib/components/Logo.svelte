<script lang="ts">
  import brandIcon from '../../assets/brand/icon.png';

  let { size = 22 }: { size?: number } = $props();
</script>

<img
  src={brandIcon}
  width={size}
  height={size}
  alt=""
  aria-hidden="true"
  class="block select-none"
  draggable="false"
/>
