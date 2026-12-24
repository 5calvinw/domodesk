<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings } from "./api";
  import Notes from "./Notes.svelte";
  import Settings from "./Settings.svelte";
  import Tasks from "./Tasks.svelte";

  const tabs = { Notes, Tasks, Settings };
  let current = $state<keyof typeof tabs>("Notes");
  let ready = $state(false);
  const Page = $derived(tabs[current]);

  onMount(async () => {
    const settings = await getSettings();
    if (!settings.server_url || !settings.has_token) current = "Settings";
    ready = true;
  });
</script>

<nav>
  {#each Object.keys(tabs) as (keyof typeof tabs)[] as tab}
    <button aria-current={current === tab ? "page" : undefined} onclick={() => (current = tab)}>
      {tab}
    </button>
  {/each}
</nav>

<main>
  {#if ready}<Page />{/if}
</main>

<style>
  nav {
    position: sticky;
    top: 0;
    display: flex;
    gap: 4px;
    padding: 12px 16px;
    background: var(--bg);
  }

  nav button {
    background: none;
    color: var(--muted);
  }

  nav button[aria-current] {
    background: var(--surface);
    color: var(--text);
  }

  main {
    padding: 4px 16px 24px;
  }
</style>
