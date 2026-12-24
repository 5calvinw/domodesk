<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, saveSettings, type Settings } from "./api";
  import { data, sync } from "./data.svelte";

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
      failed = !(await sync());
      status = failed ? data.error : "Connected. Your notes and tasks are ready.";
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
  <div>
    <form onsubmit={save}>
      <label>
        Server address
        <input class="field" bind:value={url} placeholder="http://100.x.y.z:8787" required />
      </label>
      <label>
        Token
        <input
          class="field"
          type="password"
          bind:value={token}
          placeholder={settings.has_token ? "Saved. Leave blank to keep it." : ""}
          required={!settings.has_token}
        />
      </label>
      <button class="button">Save and connect</button>
    </form>

    {#if status}<p class={failed ? "error" : "muted"} role="status">{status}</p>{/if}
    {#if settings.unsent}
      <p class="muted">Quick notes waiting to be sent: {settings.unsent}</p>
    {/if}
    {#if settings.hotkey_error}
      <p class="error">The quick note hotkey isn't working: {settings.hotkey_error}</p>
    {/if}
  </div>
{/if}

<style>
  div {
    display: grid;
    gap: 16px;
    padding: 16px;
  }

  form {
    display: grid;
    gap: 12px;
    max-width: 420px;
  }

  label {
    display: grid;
    gap: 6px;
    color: var(--muted);
  }

  .field {
    color: var(--text);
  }

  .button {
    justify-self: start;
  }
</style>
