<script lang="ts">
  import Icon from './Icon.svelte';

  let {
    view,
    size = 22
  }: {
    view: { kind: 'builtin' | 'img'; value: string };
    size?: number;
  } = $props();
</script>

{#if view.kind === 'img'}
  <img class="custom-icon-img" src={view.value} width={size} height={size} alt="" draggable="false" />
{:else}
  <Icon name={view.value} size={size} />
{/if}
