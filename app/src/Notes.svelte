<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { deleteNote, listNotes, saveNote, type Note } from "./api";

  let notes = $state<Note[]>([]);
  let draft = $state("");
  let error = $state("");
  let loaded = $state(false);

  /** Runs a change, then reloads so the list always matches the server. */
  async function run(change?: () => Promise<unknown>) {
    try {
      await change?.();
      notes = await listNotes();
      loaded = true;
      error = "";
      return true;
    } catch (e) {
      error = String(e);
      return false;
    }
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const body = draft.trim();
    if (body && (await run(() => saveNote(crypto.randomUUID(), body)))) draft = "";
  }

  function edit(note: Note, body: string) {
    if (body.trim() && body !== note.body) run(() => saveNote(note.id, body));
  }

  onMount(() => {
    run();
    // Sent when a quick capture reaches the server.
    const unlisten = listen("notes-changed", () => run());
    return () => unlisten.then((stop) => stop());
  });
</script>

<svelte:window onfocus={() => run()} />

<form onsubmit={add}>
  <input bind:value={draft} placeholder="New note" aria-label="New note" />
  <button>Add</button>
</form>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if loaded && notes.length === 0}<p class="muted">No notes yet.</p>{/if}

<ul>
  {#each notes as note (note.id)}
    <li>
      <textarea
        aria-label="Note"
        rows={Math.min(note.body.split("\n").length, 12)}
        value={note.body}
        onchange={(e) => edit(note, e.currentTarget.value)}
      ></textarea>
      <footer class="muted">
        <time>{new Date(note.created_at).toLocaleString()}</time>
        <button onclick={() => run(() => deleteNote(note.id))}>Delete</button>
      </footer>
    </li>
  {/each}
</ul>

<style>
  form {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
  }

  input,
  textarea {
    flex: 1;
    width: 100%;
  }

  li {
    margin-bottom: 12px;
  }

  footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-left: 12px;
    font-size: 12px;
  }

  footer button {
    background: none;
  }
</style>
