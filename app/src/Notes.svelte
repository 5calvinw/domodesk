<script lang="ts">
  import { deleteNote, saveNote, type Note } from "./api";
  import { data, sync } from "./data.svelte";
  import Icon from "./Icon.svelte";
  import NoteDialog, { splitNote } from "./NoteDialog.svelte";

  let draft = $state("");
  let open = $state<Note | null>(null);

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const body = draft.trim();
    if (body && (await sync(() => saveNote(crypto.randomUUID(), body)))) draft = "";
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
    {const { title, details } = $derived(splitNote(note.body))}
    <li>
      <button class="note" aria-haspopup="dialog" onclick={() => (open = note)}>
        <strong class={{ alone: !details }}>{title}</strong>
        {#if details}<span class="details">{details}</span>{/if}
        <time class="muted">{when(note.created_at)}</time>
      </button>
      <button class="remove" aria-label="Delete note" onclick={() => sync(() => deleteNote(note.id))}>
        <Icon name="trash" />
      </button>
    </li>
  {/each}
</ul>

{#if open}
  <NoteDialog note={open} onclose={() => (open = null)} />
{/if}

<style>
  .field {
    flex: 1;
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 12px;
    padding: 16px;
  }

  li {
    position: relative;
  }

  .note {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    height: 180px;
    padding: 14px;
    border: 1px solid color-mix(in srgb, var(--accent) 25%, var(--bg));
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent) 14%, var(--bg));
    box-shadow: 0 3px 8px #0005;
    text-align: left;
  }

  li:hover .note {
    background: color-mix(in srgb, var(--accent) 19%, var(--bg));
  }

  strong,
  .details {
    display: -webkit-box;
    flex: none;
    overflow: hidden;
    -webkit-box-orient: vertical;
    overflow-wrap: anywhere;
  }

  strong {
    -webkit-line-clamp: 2;
    line-clamp: 2;
    font-weight: 600;
  }

  .alone {
    -webkit-line-clamp: 6;
    line-clamp: 6;
  }

  .details {
    -webkit-line-clamp: 4;
    line-clamp: 4;
    white-space: pre-wrap;
  }

  time {
    margin-top: auto;
    font-size: 12px;
  }

  .remove {
    position: absolute;
    right: 8px;
    bottom: 8px;
  }

  li:hover .remove,
  li:focus-within .remove {
    opacity: 1;
  }
</style>
