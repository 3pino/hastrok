<script lang="ts">
  import Folder from '@lucide/svelte/icons/folder';
  import Modal from '@3pino/ui-kit-web/Modal.svelte';
  import SettingRow from '@3pino/ui-kit-web/SettingRow.svelte';

  let {
    title,
    folders,
    onpick,
    onclose,
  }: {
    title: string;
    /** Paths inside the saving folder; '' is the saving folder itself. */
    folders: string[];
    onpick: (folder: string) => void;
    onclose: () => void;
  } = $props();
</script>

<Modal {title} {onclose}>
  <div class="folders">
    {#each folders as folder (folder)}
      <SettingRow name={folder || 'Vault の直下'} icon={Folder} onclick={() => onpick(folder)} />
    {/each}
  </div>
</Modal>

<style>
  .folders {
    display: flex;
    flex-direction: column;
    overflow-wrap: anywhere;
  }
</style>
