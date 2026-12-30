<script lang="ts">
  import { onMount } from 'svelte';
  import { open as pickFolder } from '@tauri-apps/plugin-dialog';
  import Folder from '@lucide/svelte/icons/folder';
  import CornerLeftUp from '@lucide/svelte/icons/corner-left-up';
  import SettingChecks from '@3pino/app-kit-web/android/SettingChecks.svelte';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import Page from '@3pino/ui-kit-web/Page.svelte';
  import Section from '@3pino/ui-kit-web/Section.svelte';
  import SettingRow from '@3pino/ui-kit-web/SettingRow.svelte';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import { allFilesGranted, folder, isAndroid } from '../lib/native';

  let {
    current,
    onchosen,
    onaccess,
    onback,
  }: {
    current: string | null;
    onchosen: (path: string) => void;
    /** The app may read and write files. */
    onaccess: () => void;
    onback?: () => void;
  } = $props();

  let vaults = $state<string[]>([]);
  /** The folder being looked into on Android, which has no folder dialog that gives paths. */
  let browsing = $state<{ path: string; parent: string | null; folders: string[] } | null>(null);
  let granted = $state(!isAndroid);
  let message = $state('');

  const nameOf = (path: string) => path.split(/[/\\]/).filter(Boolean).pop() ?? path;

  async function search() {
    vaults = await folder.vaults().catch(() => []);
  }

  async function refresh() {
    granted = await allFilesGranted().catch(() => false);
    if (!granted) return;
    onaccess();
    await search();
  }

  async function choose(path: string) {
    try {
      await folder.set(path);
      onchosen(path);
    } catch {
      message = 'このフォルダは使えません';
    }
  }

  async function browse(path: string | null) {
    try {
      browsing = await folder.browse(path);
      message = '';
    } catch {
      message = 'このフォルダは開けません';
    }
  }

  async function other() {
    if (isAndroid) return browse(null);
    const path = await pickFolder({ directory: true, defaultPath: current ?? undefined });
    if (path) await choose(path);
  }

  onMount(() => void refresh());
</script>

<Page title="保存先" {onback}>
  {#if isAndroid}
    <SettingChecks items={[{ id: 'all_files', name: 'ファイルへのアクセス' }]} onchange={() => void refresh()} />
  {/if}
  {#if message}<StatusLine kind="error">{message}</StatusLine>{/if}

  {#if browsing}
    <Section title={browsing.path}>
      {#if browsing.parent}
        <SettingRow name="上のフォルダ" icon={CornerLeftUp} onclick={() => void browse(browsing!.parent)} />
      {/if}
      {#each browsing.folders as path (path)}
        <SettingRow name={nameOf(path)} icon={Folder} onclick={() => void browse(path)} />
      {/each}
    </Section>
    <Button variant="primary" onclick={() => choose(browsing!.path)}>このフォルダに保存</Button>
  {:else if granted}
    {#if current}
      <SettingRow name={nameOf(current)} description={current} icon={Folder} />
    {/if}
    {#if vaults.some((v) => v !== current)}
      <Section title="Vault">
        {#each vaults.filter((v) => v !== current) as path (path)}
          <SettingRow name={nameOf(path)} description={path} icon={Folder} onclick={() => choose(path)} />
        {/each}
      </Section>
    {/if}
    <Button variant={current ? 'default' : 'primary'} onclick={other}>他のフォルダ</Button>
  {/if}
</Page>
