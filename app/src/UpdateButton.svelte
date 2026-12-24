<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { installUpdate, updateVersion } from "./api";
  import Icon from "./Icon.svelte";

  let version = $state<string | null>(null);
  let installing = $state(false);
  let error = $state("");

  const check = async () => (version = await updateVersion());

  async function install() {
    installing = true;
    error = "";
    try {
      await installUpdate();
    } catch (e) {
      error = String(e);
      installing = false;
    }
  }

  onMount(() => {
    const unlisten = listen("update-ready", check);
    check();
    return () => unlisten.then((stop) => stop());
  });
</script>

{#if version}
  <button disabled={installing} onclick={install} title="Install version {version} and restart">
    <Icon name="update" />
    <span>{installing ? "Updating…" : "Update and restart"}</span>
  </button>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
{/if}

<style>
  button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 8px;
    overflow: hidden;
    border-radius: 7px;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 500;
    white-space: nowrap;
  }

  button:disabled {
    opacity: 0.6;
    cursor: default;
  }

  p {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
