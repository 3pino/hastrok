<script lang="ts">
  // The settings: where the memos are saved, the theme, and about the app. Before a folder is chosen (or while the
  // files cannot be accessed) only the folder is asked for.
  import { onMount } from 'svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import FolderIcon from '@lucide/svelte/icons/folder';
  import SettingChecks from '@3pino/app-kit-web/android/SettingChecks.svelte';
  import DiagnosticsPage from '@3pino/app-kit-web/diag/DiagnosticsPage.svelte';
  import DiagnosticsRow from '@3pino/app-kit-web/diag/DiagnosticsRow.svelte';
  import ThemePage from '@3pino/app-kit-web/theme/ThemePage.svelte';
  import ThemeRow from '@3pino/app-kit-web/theme/ThemeRow.svelte';
  import UpdateSettings from '@3pino/app-kit-web/updater/UpdateSettings.svelte';
  import Button from '@3pino/ui-kit-web/Button.svelte';
  import Page from '@3pino/ui-kit-web/Page.svelte';
  import Section from '@3pino/ui-kit-web/Section.svelte';
  import SettingRow from '@3pino/ui-kit-web/SettingRow.svelte';
  import { watchSubSlide } from '@3pino/ui-kit-web/slide.svelte';
  import StatusLine from '@3pino/ui-kit-web/StatusLine.svelte';
  import FolderPicker from './FolderPicker.svelte';
  import { allFilesGranted, folder, isAndroid, memos } from '../lib/native';
  import { theme } from '../lib/theme';
  import { updater } from '../lib/updater';

  let {
    current,
    picking,
    onpicking,
    sub,
    onsub,
    onchosen,
    onaccess,
    onback,
  }: {
    /** The saving folder. */
    current: string | null;
    /** The folder shown while the one for new memos is picked; `null` when it is not. */
    picking: string | null;
    onpicking: (picking: string | null) => void;
    /** The page opened from the settings. */
    sub: 'theme' | 'diag' | null;
    onsub: (sub: 'theme' | 'diag' | null) => void;
    onchosen: (path: string) => void;
    /** The app may read and write files. */
    onaccess: () => void;
    /** Left out while the folder has to be chosen first. */
    onback?: () => void;
  } = $props();

  let granted = $state(!isAndroid);
  let message = $state('');
  /** The folder for new memos, inside the saving folder. */
  let newMemos = $state<string | null>(null);
  let folders = $state<string[]>([]);
  /** What the update and the diagnostic log have to say, shown in place. */
  let updateNotice = $state('');
  let diagNotice = $state.raw<{ text: string; error: boolean; action?: { label: string; run: () => void } } | null>(null);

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

  function diagContext(): [string, string][] {
    return [
      ['platform', isAndroid ? 'android' : 'desktop'],
      ['folderChosen', String(current !== null)],
      ['filesAccess', String(granted)],
      ['touchPoints', String(navigator.maxTouchPoints)],
      ['screen', `${window.innerWidth}x${window.innerHeight} @${window.devicePixelRatio}`],
    ];
  }

  $effect(() => {
    if (updater.state.kind === 'checking') updateNotice = '';
  });

  watchSubSlide(
    () => sub,
    (value) => (value ? 1 : 0),
  );

  onMount(() => {
    void updater.loadVersion();
    void refresh();
  });
</script>

{#snippet saving()}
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
{/snippet}

{#if onback && sub === 'theme'}
  <ThemePage {theme} onback={() => onsub(null)} />
{:else if onback && sub === 'diag'}
  <DiagnosticsPage
    onback={() => {
      diagNotice = null;
      onsub(null);
    }}
    context={diagContext}
    notify={(text, kind, action) => (diagNotice = { text, error: kind === 'error', action })}
  >
    {#snippet extra()}
      {#if diagNotice}
        <StatusLine kind={diagNotice.error ? 'error' : 'muted'}>{diagNotice.text}</StatusLine>
        {#if diagNotice.action}
          <div><Button onclick={diagNotice.action.run}>{diagNotice.action.label}</Button></div>
        {/if}
      {/if}
    {/snippet}
  </DiagnosticsPage>
{:else if onback}
  <Page title="設定" {onback}>
    <Section title="保存先">
      {@render saving()}
    </Section>
    <!-- On a phone only with a Pinohub which has the themes -->
    {#if theme.state?.available}
      <Section title="外観">
        <ThemeRow {theme} onclick={() => onsub('theme')} />
      </Section>
    {/if}
    <Section title="アプリについて">
      <UpdateSettings {updater} appName="Hastrok" notify={(text) => (updateNotice = text)} />
      {#if updateNotice}<StatusLine kind="muted">{updateNotice}</StatusLine>{/if}
      <DiagnosticsRow onclick={() => onsub('diag')} />
    </Section>
  </Page>
{:else}
  <Page title="保存先">
    {@render saving()}
  </Page>
{/if}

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
