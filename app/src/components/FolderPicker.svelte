<script lang="ts">
  import ChevronLeft from '@lucide/svelte/icons/chevron-left';
  import Folder from '@lucide/svelte/icons/folder';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import IconButton from '@3pino/ui-kit-web/IconButton.svelte';
  import Modal from '@3pino/ui-kit-web/Modal.svelte';
  import SettingRow from '@3pino/ui-kit-web/SettingRow.svelte';
  import { childrenOf, nameOf, parentOf } from '../lib/tree';

  let {
    title,
    folders,
    at,
    confirm,
    allowed = () => true,
    hidden = '',
    onat,
    onpick,
    onclose,
  }: {
    title: string;
    /** All the folders, as paths inside the saving folder. */
    folders: string[];
    /** The folder shown; '' is the saving folder itself. */
    at: string;
    /** The label of the button that takes the folder shown. */
    confirm: string;
    /** Whether the folder shown can be taken. */
    allowed?: (folder: string) => boolean;
    /** A folder left out of the list: neither it nor what is in it can be taken. */
    hidden?: string;
    onat: (folder: string) => void;
    onpick: (folder: string) => void;
    onclose: () => void;
  } = $props();

  const inside = $derived(childrenOf(folders, at).filter((folder) => folder !== hidden));
</script>

<Modal {title} {onclose}>
  <div class="where">
    {#if at}<IconButton label="上のフォルダ" icon={ChevronLeft} onclick={() => onat(parentOf(at))} />{/if}
    <span>{at ? at.split('/').join(' / ') : 'Vault の直下'}</span>
  </div>
  <div class="folders">
    {#each inside as folder (folder)}
      <SettingRow name={nameOf(folder)} icon={Folder} onclick={() => onat(folder)} />
    {/each}
  </div>
  <div class="modal-actions">
    <Button onclick={onclose}>キャンセル</Button>
    <Button variant="primary" disabled={!allowed(at)} onclick={() => onpick(at)}>{confirm}</Button>
  </div>
</Modal>

<style>
  .where {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: 34px;
    margin-bottom: var(--space-4);
    color: var(--text-muted);
    overflow-wrap: anywhere;
  }

  .folders {
    display: flex;
    flex-direction: column;
    max-height: 45dvh;
    margin-bottom: var(--space-6);
    overflow-y: auto;
    overflow-wrap: anywhere;
  }
</style>
