<script lang="ts">
  import { deleteTask, saveTask, type Task } from "./api";
  import { data, dueState, sync, type Due } from "./data.svelte";
  import Icon from "./Icon.svelte";

  /** Shows only tasks in this due state, or every task with Open and Done tabs. */
  let { due }: { due: Due | null } = $props();

  let title = $state("");
  let date = $state("");
  let partialDate = $state(false);
  let showDone = $state(false);

  const tasks = $derived(
    data.tasks.filter((t) => (due ? dueState(t) === due : t.done === showDone)),
  );
  const tones = { overdue: "--red", today: "--orange", upcoming: "--blue" };

  function tone(task: Task) {
    const state = dueState(task);
    return state && `var(${tones[state]})`;
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const task = {
      id: crypto.randomUUID(),
      title: title.trim(),
      due_date: date || null,
      done: false,
    };
    if (task.title && (await sync(() => saveTask(task)))) {
      title = date = "";
      partialDate = false;
    }
  }

  function label(task: Task) {
    if (dueState(task) === "today") return "Today";
    // Noon avoids the date shifting across time zones.
    return new Date(`${task.due_date}T12:00`).toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
    });
  }
</script>

{#if !due}
  <div class="tabs">
    <button aria-pressed={!showDone} onclick={() => (showDone = false)}>Open</button>
    <button aria-pressed={showDone} onclick={() => (showDone = true)}>Done</button>
  </div>
  <form class="composer" onsubmit={add}>
    <input class="field title" bind:value={title} placeholder="New task" aria-label="New task" />
    <!-- WebKit shows today's date in an empty date input, as if it were set. -->
    <div class={["date", { empty: !date && !partialDate }]}>
      <input
        class="field"
        type="date"
        bind:value={date}
        aria-label="Due date"
        onblur={(e) => (partialDate = e.currentTarget.validity.badInput)}
      />
      <span class="muted" aria-hidden="true">Due date</span>
    </div>
    <button class="button">Add</button>
  </form>
{/if}

{#if data.status === "connected" && tasks.length === 0}
  <p class="muted message">Nothing here.</p>
{/if}

<ul>
  {#each tasks as task (task.id)}
    <li class="row">
      <label>
        <input
          type="checkbox"
          checked={task.done}
          onchange={(e) => {
            const done = e.currentTarget.checked;
            sync(() => saveTask({ ...task, done }));
          }}
        />
        <span class={{ muted: task.done }}>{task.title}</span>
      </label>
      {#if task.due_date}
        <time class="tag" datetime={task.due_date} style:--tone={tone(task)}>
          {label(task)}
        </time>
      {/if}
      <button class="remove" aria-label="Delete task" onclick={() => sync(() => deleteTask(task.id))}>
        <Icon name="trash" />
      </button>
    </li>
  {/each}
</ul>

<style>
  .tabs {
    display: flex;
    gap: 16px;
    padding: 0 16px;
    border-bottom: 1px solid var(--line);
  }

  .tabs button {
    height: 40px;
    margin-bottom: -1px;
    border-bottom: 1px solid transparent;
    color: var(--muted);
  }

  .tabs button[aria-pressed="true"] {
    border-color: var(--text);
    color: var(--text);
  }

  .title {
    flex: 1;
  }

  .date {
    position: relative;
  }

  .date .field {
    width: 136px;
  }

  .date span {
    display: none;
    position: absolute;
    inset: 5px auto auto 15px;
    pointer-events: none;
  }

  .empty:not(:focus-within) span {
    display: block;
  }

  .empty:not(:focus-within) ::-webkit-datetime-edit {
    opacity: 0;
  }

  label {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
    padding: 10px 0;
  }

  label span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  [type="checkbox"] {
    appearance: none;
    flex: none;
    width: 14px;
    height: 14px;
    margin: 0;
    border: 1px solid #5a5a5a;
    border-radius: 3px;
  }

  [type="checkbox"]:checked {
    border-color: var(--accent);
    background: var(--accent);
  }

  [type="checkbox"]:checked::after {
    content: "";
    display: block;
    width: 4px;
    height: 7px;
    margin: 1px auto;
    border: solid var(--on-accent);
    border-width: 0 1.5px 1.5px 0;
    transform: rotate(45deg);
  }
</style>
