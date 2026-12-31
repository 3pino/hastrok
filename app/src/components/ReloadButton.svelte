<script lang="ts">
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import IconButton from '@3pino/ui-kit-web/IconButton.svelte';

  // Reloading says nothing by itself: the icon turns until it is done, and whatever went wrong is shown where
  // the caller keeps its errors.
  let { onreload }: { onreload: () => Promise<unknown> } = $props();

  /** One turn of the icon, ms: it turns at least once, so that a reload that is done at once is seen too. */
  const TURN_MS = 800;
  let turning = $state(false);

  async function run() {
    if (turning) return;
    turning = true;
    const turn = new Promise((done) => setTimeout(done, TURN_MS));
    try {
      await onreload();
    } finally {
      await turn;
      turning = false;
    }
  }
</script>

<IconButton
  label="再読み込み"
  icon={RefreshCw}
  class={turning ? 'turning' : ''}
  aria-busy={turning || undefined}
  onclick={() => void run()}
/>

<style>
  :global(.icon-btn.turning svg) {
    animation: turn 800ms linear infinite;
  }

  @keyframes -global-turn {
    to {
      rotate: 360deg;
    }
  }
</style>
