<script lang="ts">
  import { deleteNote, saveNote, type Note } from "./api";
  import { data, sync } from "./data.svelte";
  import Icon from "./Icon.svelte";

  let draft = $state("");

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const body = draft.trim();
    if (body && (await sync(() => saveNote(crypto.randomUUID(), body)))) draft = "";
  }

  function edit(note: Note, body: string) {
    if (body.trim() && body !== note.body) sync(() => saveNote(note.id, body));
  }

  const when = (ms: number) =>
    new Date(ms).toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "numeric",
      minute: "2-digit",
    });
</script>

<form class="composer" onsubmit={add}>
  <input class="field" bind:value={draft} placeholder="New note" aria-label="New note" />
  <button class="button">Add</button>
</form>

{#if data.status === "connected" && data.notes.length === 0}
  <p class="muted message">No notes yet.</p>
{/if}

<ul>
  {#each data.notes as note (note.id)}
    <li class="row">
      <textarea
        aria-label="Note"
        rows={Math.min(note.body.split("\n").length, 12)}
        value={note.body}
        onchange={(e) => edit(note, e.currentTarget.value)}
      ></textarea>
      <time class="muted">{when(note.created_at)}</time>
      <button class="remove" aria-label="Delete note" onclick={() => sync(() => deleteNote(note.id))}>
        <Icon name="trash" />
      </button>
    </li>
  {/each}
</ul>

<style>
  .field {
    flex: 1;
  }

  textarea {
    flex: 1;
    min-width: 0;
    margin: 10px 0;
    field-sizing: content;
    outline: none;
  }

  time {
    font-size: 12px;
    white-space: nowrap;
  }
</style>
