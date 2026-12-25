<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { openLink, saveTask, type Link, type Task } from "./api";
  import { data, sync } from "./data.svelte";
  import DateField from "./DateField.svelte";
  import Icon from "./Icon.svelte";

  let { task }: { task: Task } = $props();

  let dialog: HTMLDialogElement;
  // A copy, so a reload can't replace what is being typed.
  const draft = $state(
    untrack(() => ({
      title: task.title,
      due: task.due_date ?? "",
      description: task.description,
      checklist: task.checklist.map((item) => ({ ...item })),
      links: task.links.map((link) => ({ ...link })),
    })),
  );
  let newItem = $state("");
  let newUrl = $state("");
  let newName = $state("");
  let saving = $state(false);
  let failed = $state(false);
  let error = $state("");

  const done = $derived(draft.checklist.filter((item) => item.done).length);
  const changes = $derived({
    title: draft.title.trim() || task.title,
    due_date: draft.due || null,
    description: draft.description,
    checklist: draft.checklist.filter((item) => item.text.trim()),
    links: draft.links,
  });
  let saved = untrack(() => JSON.stringify(changes));
  let running: Promise<boolean> | null = null;

  // Saves shortly after the last change.
  $effect(() => {
    if (JSON.stringify(changes) === saved) return;
    const timer = setTimeout(save, 800);
    return () => clearTimeout(timer);
  });

  /** One save at a time, so an older one can't land last. */
  function save() {
    running ??= saveChanges().finally(() => (running = null));
    return running;
  }

  async function saveChanges() {
    saving = true;
    let ok = true;
    while (ok && JSON.stringify(changes) !== saved) {
      const next = JSON.stringify(changes);
      // It may have been moved since this opened.
      const { id, status, position } = data.tasks.find((t) => t.id === task.id) ?? task;
      ok = await sync(() => saveTask({ id, status, position, ...JSON.parse(next) }));
      if (ok) saved = next;
    }
    saving = false;
    failed = !ok;
    error = ok ? "" : data.error;
    return ok;
  }

  function addItem() {
    const text = newItem.trim();
    if (text) draft.checklist.push({ text, done: false });
    newItem = "";
  }

  /** False if there's something in the box that isn't a link. */
  function addLink() {
    const text = newUrl.trim();
    if (!text) return true;
    const url = webAddress(text);
    if (!url) {
      error = "That isn't a web address";
      return false;
    }
    draft.links.push({ name: newName.trim(), url });
    newUrl = newName = error = "";
    return true;
  }

  function webAddress(text: string) {
    try {
      const url = new URL(/^https?:\/\//i.test(text) ? text : `https://${text}`);
      return /[.:]|^localhost$/.test(url.hostname) ? url.href : null;
    } catch {
      return null;
    }
  }

  const label = (link: Link) =>
    link.name || link.url.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");

  const open = (link: Link) => openLink(link.url).catch((e) => (error = String(e)));

  /** Stays open if something can't be saved, so it isn't lost. */
  async function close() {
    addItem();
    if (addLink() && (await save())) dialog.close();
  }

  const onsubmit = (event: SubmitEvent, add: () => void) => {
    event.preventDefault();
    add();
  };

  onMount(() => dialog.showModal());
</script>

<dialog
  bind:this={dialog}
  aria-label="Task"
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclose={() => (data.openTask = null)}
>
  <header>
    <!-- svelte-ignore a11y_autofocus -->
    <input class="title" bind:value={draft.title} aria-label="Title" autofocus />
    <button class="icon-button" aria-label="Close" onclick={close}><Icon name="close" /></button>
  </header>

  <div class="columns">
    <section class="main">
      <h2>Description</h2>
      <textarea
        class="description"
        bind:value={draft.description}
        aria-label="Description"
        placeholder="Add more detail"
      ></textarea>
    </section>
    <div class="side">
      <section>
        <h2>Due date</h2>
        <DateField bind:value={draft.due} />
      </section>

      <section>
        <h2>
          Checklist
          {#if draft.checklist.length}<span>{done}/{draft.checklist.length}</span>{/if}
        </h2>
        <ul>
          {#each draft.checklist as item, i}
            <li>
              <input type="checkbox" bind:checked={item.done} aria-label="Done: {item.text}" />
              <!-- Wraps long items. Enter would otherwise add a line. -->
              <textarea
                class={["text", { muted: item.done }]}
                rows="1"
                bind:value={item.text}
                onkeydown={(e) => e.key === "Enter" && e.preventDefault()}
                aria-label="Item"
              ></textarea>
              <button
                class="icon-button"
                aria-label="Remove {item.text}"
                onclick={() => draft.checklist.splice(i, 1)}
              >
                <Icon name="close" />
              </button>
            </li>
          {/each}
        </ul>
        <form onsubmit={(e) => onsubmit(e, addItem)}>
          <input class="field" bind:value={newItem} placeholder="New item" aria-label="New item" />
          <button class="button">Add</button>
        </form>
      </section>

      <section>
        <h2>Links</h2>
        <ul>
          {#each draft.links as link, i}
            <li>
              <button class="link" title={link.url} onclick={() => open(link)}>
                <Icon name="link" /><span>{label(link)}</span>
              </button>
              <button
                class="icon-button"
                aria-label="Remove {label(link)}"
                onclick={() => draft.links.splice(i, 1)}
              >
                <Icon name="close" />
              </button>
            </li>
          {/each}
        </ul>
        <form class="new-link" onsubmit={(e) => onsubmit(e, addLink)}>
          <input class="field" bind:value={newUrl} placeholder="Paste a link" aria-label="New link" />
          {#if newUrl.trim()}
            <input
              class="field"
              bind:value={newName}
              placeholder="Name (optional)"
              aria-label="Link name"
            />
            <button class="button">Add link</button>
          {/if}
        </form>
      </section>
    </div>
  </div>

  <footer>
    {#if error}<p class="error" role="alert">{error}</p>
    {:else}<p class="muted">{saving ? "Saving…" : "Changes save by themselves."}</p>{/if}
    {#if failed}
      <button class="button" onclick={() => dialog.close()}>Close without saving</button>
    {/if}
  </footer>
</dialog>

<style>
  dialog {
    width: min(820px, calc(100vw - 32px));
    padding: 24px;
  }

  dialog[open] {
    display: grid;
    gap: 20px;
  }

  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 330px;
    gap: 28px;
  }

  /* The description fills the height of the column. */
  .main {
    grid-template-rows: auto 1fr;
  }

  .side {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 24px;
    padding-left: 28px;
    border-left: 1px solid var(--line);
  }

  @media (max-width: 700px) {
    .columns {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }

    .side {
      padding: 0;
      border: 0;
    }
  }

  header,
  footer,
  form,
  li {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .title {
    flex: 1;
    min-width: 0;
    padding: 2px 0;
    border-bottom: 1px solid transparent;
    font-size: 17px;
    font-weight: 500;
  }

  .title:focus {
    border-color: var(--edge);
    outline: none;
  }

  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
  }

  h2 {
    margin: 0;
    font-size: 13px;
    font-weight: 500;
  }

  h2 span {
    color: var(--muted);
    font-weight: 400;
  }

  .description {
    width: 100%;
    min-height: 220px;
    padding: 8px 12px;
    border: 1px solid var(--edge);
    border-radius: 8px;
    background: var(--hover);
    field-sizing: content;
  }

  li {
    min-height: 30px;
  }

  .text {
    field-sizing: content;
    overflow-wrap: anywhere;
  }

  .text,
  .link {
    flex: 1;
    min-width: 0;
  }

  .link {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--blue);
    text-align: left;
  }

  .link span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .link:hover span {
    text-decoration: underline;
  }

  form .field {
    flex: 1;
  }

  .new-link {
    display: grid;
  }

  footer p {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
