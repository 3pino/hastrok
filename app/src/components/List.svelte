<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { applyChanges, type Stroke } from '../lib/model';
  import { thumbnail } from '../lib/render';
  import { sampleStrokes } from '../lib/sample';
  import { allFiles, ink, isAndroid, isLinux, isWindows, memos, openNativePen, perf, vault, type MemoInfo } from '../lib/native';
  import { parseEntries, report } from '../lib/report';

  let { onopen }: { onopen: (id: string, strokes: Stroke[], openedAt: number) => void } = $props();

  let list = $state<MemoInfo[]>([]);
  let grid = $state<HTMLDivElement>();
  let needsAccess = $state(false);
  let launchText = $state('');
  let vaultText = $state('');
  let vaultPath = $state('');
  let memoryText = $state('');
  let message = $state('');

  const newId = () => new Date().toISOString().replace(/[^0-9]/g, '').slice(0, 17);

  /** Memos to fill the list with on the first run, so that opening it costs what a used list would. */
  async function makeSamples() {
    for (let n = 1; n <= 40; n++) {
      const strokes = sampleStrokes(60, n, 40, 40, 10);
      await memos.save(`sample-${String(n).padStart(2, '0')}`, JSON.stringify({ strokes }), thumbnail(strokes));
    }
  }

  async function painted() {
    await tick();
    await Promise.all([...(grid?.querySelectorAll('img') ?? [])].map((img) => img.decode().catch(() => {})));
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  }

  async function open(id: string) {
    const openedAt = performance.now();
    const { base, log } = await memos.load(id);
    onopen(id, applyChanges(JSON.parse(base).strokes, log), openedAt);
  }

  async function scanVault() {
    needsAccess = !(await allFiles.granted().catch(() => false));
    if (needsAccess) return null;
    const path = await vault.find();
    if (!path) {
      vaultText = 'Vault が見つかりません';
      return null;
    }
    vaultPath = path;
    vaultText = 'Vault を確認中';
    const scan = await vault.scan(path);
    vaultText = `Vault: ${scan.files} ファイル・メモ ${scan.memos} 件・${scan.ms} ms`;
    return scan;
  }

  async function grant() {
    // Through Shizuku when it is running, else on Android's own page; `shown` searches when the user is back
    const refused = await allFiles.fix().catch(String);
    if (refused) await ink.allFilesPage();
    else await scanVault();
  }

  function shown() {
    if (document.visibilityState === 'visible' && needsAccess) void scanVault();
  }

  async function copy() {
    await navigator.clipboard.writeText(report(parseEntries(await perf.read())));
    message = 'コピーしました';
  }

  onMount(() => {
    void (async () => {
      list = await memos.list();
      const firstRun = list.length === 0;
      if (firstRun) {
        await makeSamples();
        list = await memos.list();
      }
      await painted();
      const launch = await perf.launch();
      if (launch.first) launchText = `起動 ${Math.round(launch.sinceStartMs)} ms`;
      const scan = await scanVault();
      const memory = await perf.memory();
      const memoryMb = Math.round(memory.kb / 1024);
      memoryText = `メモリ ${memoryMb} MB`;
      if (launch.first) {
        await perf.log({
          type: 'launch',
          first: true,
          firstRun,
          listMs: Math.round(launch.sinceStartMs),
          memoryMb,
          processes: memory.processes,
          vault: scan,
          screen: `${window.innerWidth}x${window.innerHeight}@${window.devicePixelRatio}`,
          agent: navigator.userAgent,
        });
      }
    })().catch((error) => (message = String(error)));
  });
</script>

<svelte:document onvisibilitychange={shown} />

<div class="screen">
  <div class="bar">
    <strong>Hastrok 試作</strong>
    <span class="spacer"></span>
    {#if isLinux || isWindows}
      <button class="btn" onclick={() => void openNativePen(true)}>ネイティブの線</button>
    {/if}
    <button class="btn" onclick={copy}>結果をコピー</button>
    <button class="btn" disabled={list.length === 0} onclick={() => open(list[0].id)}>前回のメモ</button>
    <button class="btn primary" onclick={() => onopen(newId(), [], performance.now())}>新しい白紙</button>
  </div>
  <div class="grid" bind:this={grid}>
    {#each list as memo (memo.id)}
      <button class="memo" onclick={() => open(memo.id)} aria-label={memo.id}>
        {#if memo.thumb}<img src={memo.thumb} alt="" />{/if}
      </button>
    {/each}
  </div>
  <div class="status">
    {#if isAndroid && needsAccess}
      <button class="btn" onclick={grant}>ファイルの許可</button>
    {/if}
    <span>{launchText}</span>
    <span title={vaultPath}>{vaultText}</span>
    <span>{memoryText}</span>
    <span>{message}</span>
  </div>
</div>

<style>
  .grid {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    align-content: start;
    /* The cards clip their picture, so without this their rows are squeezed into the height of the list */
    grid-auto-rows: max-content;
    gap: var(--space-6);
    padding: var(--space-6);
  }

  .memo {
    aspect-ratio: 3 / 2;
    padding: 0;
    overflow: hidden;
    background: var(--paper);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    cursor: pointer;
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }

  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-6);
    padding: var(--space-3) var(--space-4);
    font-size: var(--fs-sm);
    color: var(--text-muted);
    border-top: 1px solid var(--border);
  }
</style>
