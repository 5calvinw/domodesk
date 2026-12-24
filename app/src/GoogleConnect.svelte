<script lang="ts">
  import { connectGoogle } from "./api";
  import { calendar } from "./calendar.svelte";

  let { onconnected }: { onconnected: () => void } = $props();

  let waiting = $state(false);
  let error = $state("");
  let attempt = 0;

  // Can be pressed again, in case the browser tab was closed.
  async function connect() {
    const current = ++attempt;
    waiting = true;
    error = "";
    try {
      await connectGoogle();
      onconnected();
    } catch (e) {
      if (current === attempt) error = String(e);
    }
    if (current === attempt) waiting = false;
  }
</script>

{#if calendar.google?.configured}
  <button class="button" onclick={connect}>
    {waiting ? "Open the browser again" : "Connect Google Calendar"}
  </button>
  {#if waiting}<span class="muted" role="status">Finish signing in in your browser.</span>{/if}
  {#if error}<span class="error" role="alert">{error}</span>{/if}
{:else}
  <span class="muted">
    To see and add Google Calendar events, set up Google on your server. The README has the steps.
  </span>
{/if}
