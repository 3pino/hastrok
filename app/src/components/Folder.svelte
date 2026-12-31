<script lang="ts">
  import { onMount } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import FolderIcon from '@lucide/svelte/icons/folder';
  import SettingChecks from '@3pino/app-kit-web/android/SettingChecks.svelte';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import Page from '@3pino/ui-kit-web/Page.svelte';
  import SettingRow from '@3pino/ui-kit-web/SettingRow.svelte';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import FolderPicker from './FolderPicker.svelte';
  import { allFilesGranted, folder, isAndroid, memos } from '../lib/native';

  let {
    current,
    picking,
    onpicking,
    onchosen,
    onaccess,
    onback,
  }: {
    /** The saving folder. */
    current: string | null;
    /** The folder shown while the one for new memos is picked; `null` when it is not. */
    picking: string | null;
    onpicking: (picking: string | null) => void;
    onchosen: (path: string) => void;
    /** The app may read and write files. */
    onaccess: () => void;
    onback?: () => void;
  } = $props();

  let granted = $state(!isAndroid);
  let message = $state('');
  /** The folder for new memos, inside the saving folder. */
  let newMemos = $state<string | null>(null);
  let folders = $state<string[]>([]);

  const folderName = (path: string) => path.split(/[/\\]/).filter(Boolean).pop() ?? path;

  async function loadNewMemos() {
    if (current === null) return;
    newMemos = await folder.newMemos().catch(() => null);
  }

  async function refresh() {
    granted = await allFilesGranted().catch(() => false);
    if (!granted) return;
    onaccess();
    await loadNewMemos();
  }

  async function choose() {
    message = '';
    try {
      const path = isAndroid
        ? await folder.pick()
        : await openDialog({ directory: true, defaultPath: current ?? undefined });
      if (!path) return;
      await folder.set(path);
      onchosen(path);
    } catch {
      message = 'このフォルダは使えません';
    }
  }

  async function chooseNewMemos() {
    message = '';
    try {
      const listed = (await memos.list()).folders.map((f) => f.path);
      // The folder chosen now may not be there yet, nor the ones above it
      const chosen = (newMemos || 'hastrok').split('/');
      const above = chosen.map((_, i) => chosen.slice(0, i + 1).join('/'));
      folders = [...new Set([...listed, ...above])].sort();
      onpicking('');
    } catch {
      message = '保存先を開けません';
    }
  }

  async function setNewMemos(path: string) {
    onpicking(null);
    try {
      await folder.setNewMemos(path);
      newMemos = path;
    } catch {
      message = 'このフォルダは使えません';
    }
  }

  onMount(() => void refresh());
</script>

<Page title="保存先" {onback}>
  {#if isAndroid}
    <SettingChecks items={[{ id: 'all_files', name: 'ファイルへのアクセス' }]} onchange={() => void refresh()} />
  {/if}
  {#if message}<StatusLine kind="error">{message}</StatusLine>{/if}

  {#if granted}
    {#if current === null}
      <Button variant="primary" onclick={choose}>Vault のフォルダを選択</Button>
    {:else}
      <SettingRow name="Vault" description={current} icon={FolderIcon} onclick={choose} />
      {#if newMemos !== null}
        <SettingRow
          name="新しいメモの保存先"
          description={newMemos ? `${folderName(current)}/${newMemos}` : folderName(current)}
          icon={FolderIcon}
          onclick={chooseNewMemos}
        />
      {/if}
    {/if}
  {/if}
</Page>

{#if picking !== null}
  <FolderPicker
    title="新しいメモの保存先"
    {folders}
    at={picking}
    confirm="このフォルダを選択"
    onat={onpicking}
    onclose={() => onpicking(null)}
    onpick={(path) => void setNewMemos(path)}
  />
{/if}
