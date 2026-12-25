<script lang="ts" module>
  /** A note's first line is its title, and the rest is its description. */
  export function splitNote(body: string) {
    const [title, ...rest] = body.trim().split("\n");
    return { title: title.trim(), details: rest.join("\n").replace(/^\s*\n/, "") };
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { saveNote, type Note } from "./api";
  import { data, sync } from "./data.svelte";
  import Icon from "./Icon.svelte";

  let { note, onclose }: { note: Note; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  let detailsField: HTMLTextAreaElement;
  // The dialog keeps its own copy, so a reload can't replace what's being typed.
  // svelte-ignore state_referenced_locally
  const before = splitNote(note.body);
  let title = $state(before.title);
  let details = $state(before.details);
  let saving = $state(false);
  let failed = $state(false);

  /** Saves any changes, and stays open if they can't be saved. */
  async function done() {
    if (saving) return;
    const body = `${title}\n${details}`.trim();
    if (body && (title !== before.title || details !== before.details)) {
      saving = true;
      failed = !(await sync(() => saveNote(note.id, body)));
      saving = false;
      if (failed) return;
    }
    dialog.close();
  }

  function titleKey(event: KeyboardEvent) {
    if (event.key !== "Enter" || event.isComposing) return;
    event.preventDefault();
    detailsField.focus();
  }

  onMount(() => {
    dialog.showModal();
    detailsField.focus();
  });
</script>

<dialog
  bind:this={dialog}
  {onclose}
  oncancel={(e) => {
    e.preventDefault();
    done();
  }}
  aria-label="Note"
>
  <header>
    <textarea
      class="title"
      rows={Math.max(1, Math.ceil(title.length / 45))}
      bind:value={title}
      onkeydown={titleKey}
      readonly={saving}
      placeholder="Title"
      aria-label="Title"
    ></textarea>
    <button class="icon-button" aria-label="Close" onclick={done}><Icon name="close" /></button>
  </header>
  <textarea
    class="details"
    rows={Math.min(Math.max(details.split("\n").length, 8), 18)}
    bind:this={detailsField}
    bind:value={details}
    readonly={saving}
    placeholder="Add a description"
    aria-label="Description"
  ></textarea>
  {#if failed}
    <footer>
      <p class="error" role="alert">{data.error}</p>
      <button class="button" onclick={() => dialog.close()}>Discard changes</button>
      <button class="button" onclick={done}>Try again</button>
    </footer>
  {/if}
</dialog>

<style>
  dialog {
    width: min(520px, calc(100vw - 32px));
    border-color: color-mix(in srgb, var(--accent) 35%, var(--bg));
    background: color-mix(in srgb, var(--accent) 12%, var(--bg));
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }

  textarea {
    display: block;
    width: 100%;
    outline: none;
  }

  .title {
    flex: 1;
    min-width: 0;
    max-height: 30vh;
    font-size: 16px;
    font-weight: 500;
  }

  .details {
    max-height: 60vh;
    margin-top: 12px;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }

  footer p {
    flex: 1 1 100%;
    overflow-wrap: anywhere;
  }
</style>
