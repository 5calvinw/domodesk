<script lang="ts">
  import { onMount } from "svelte";
  import { calendarStatus, disconnectGoogle, getSettings, saveSettings, type Settings } from "./api";
  import { calendar } from "./calendar.svelte";
  import { data, sync } from "./data.svelte";
  import GoogleConnect from "./GoogleConnect.svelte";

  let settings = $state<Settings>();
  let url = $state("");
  let token = $state("");
  let status = $state("");
  let failed = $state(false);
  let googleError = $state("");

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
      if (!failed) loadGoogle();
      status = failed ? data.error : "Connected. Your notes and tasks are ready.";
    } catch (e) {
      status = String(e);
      failed = true;
    }
    await load();
  }

  async function loadGoogle() {
    try {
      calendar.google = await calendarStatus();
      googleError = "";
    } catch (e) {
      googleError = String(e);
    }
  }

  async function disconnect() {
    try {
      await disconnectGoogle();
      calendar.events = [];
    } catch (e) {
      googleError = String(e);
      return;
    }
    await loadGoogle();
  }

  onMount(async () => {
    await load();
    if (settings?.server_url && settings.has_token) loadGoogle();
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
    {#if calendar.google}
      <section>
        <h2>Google Calendar</h2>
        {#if calendar.google.connected}
          <span class="muted">Connected on all your computers.</span>
          <button class="button" onclick={disconnect}>Disconnect</button>
        {:else}<GoogleConnect onconnected={loadGoogle} />{/if}
      </section>
    {/if}
    {#if googleError}<p class="error" role="alert">{googleError}</p>{/if}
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

  section {
    display: grid;
    justify-items: start;
    gap: 8px;
    max-width: 420px;
  }

  h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 500;
  }

  .field {
    color: var(--text);
  }

  .button {
    justify-self: start;
  }
</style>
