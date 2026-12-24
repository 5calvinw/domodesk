<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, listNotes, saveSettings, type Settings } from "./api";

  let settings = $state<Settings>();
  let url = $state("");
  let token = $state("");
  let status = $state("");
  let failed = $state(false);

  async function load() {
    settings = await getSettings();
    url = settings.server_url;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    status = "Connecting…";
    failed = false;
    try {
      await saveSettings(url, token);
      token = "";
      await listNotes();
      status = "Connected";
    } catch (e) {
      status = String(e);
      failed = true;
    }
    await load();
  }

  onMount(() => {
    load();
  });
</script>

{#if settings}
  <form onsubmit={save}>
    <label>
      Server address
      <input bind:value={url} placeholder="http://100.x.y.z:8787" required />
    </label>
    <label>
      Token
      <input
        type="password"
        bind:value={token}
        placeholder={settings.has_token ? "Saved. Leave blank to keep it." : ""}
        required={!settings.has_token}
      />
    </label>
    <button>Save and connect</button>
  </form>

  {#if status}<p class={failed ? "error" : "muted"} role="status">{status}</p>{/if}
  {#if settings.unsent}
    <p class="muted">Quick notes waiting to be sent: {settings.unsent}</p>
  {/if}
  {#if settings.hotkey_error}
    <p class="error">The quick note hotkey isn't working: {settings.hotkey_error}</p>
  {/if}
{/if}

<style>
  form {
    display: grid;
    gap: 12px;
    max-width: 420px;
  }

  label {
    display: grid;
    gap: 4px;
  }
</style>
