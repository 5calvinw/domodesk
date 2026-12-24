<script lang="ts">
  import { onMount } from "svelte";
  import { deleteTask, listTasks, saveTask, type Task } from "./api";

  let tasks = $state<Task[]>([]);
  let title = $state("");
  let due = $state("");
  let error = $state("");
  let loaded = $state(false);

  /** Runs a change, then reloads so the list always matches the server. */
  async function run(change?: () => Promise<unknown>) {
    try {
      await change?.();
      tasks = await listTasks();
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
    const task = {
      id: crypto.randomUUID(),
      title: title.trim(),
      due_date: due || null,
      done: false,
    };
    if (task.title && (await run(() => saveTask(task)))) title = due = "";
  }

  onMount(() => {
    run();
  });
</script>

<svelte:window onfocus={() => run()} />

<form onsubmit={add}>
  <input class="title" bind:value={title} placeholder="New task" aria-label="New task" />
  <input type="date" bind:value={due} aria-label="Due date" />
  <button>Add</button>
</form>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if loaded && tasks.length === 0}<p class="muted">No tasks yet.</p>{/if}

<ul>
  {#each tasks as task (task.id)}
    <li class={{ done: task.done }}>
      <label>
        <input
          type="checkbox"
          checked={task.done}
          onchange={(e) => {
            const done = e.currentTarget.checked;
            run(() => saveTask({ ...task, done }));
          }}
        />
        <span>{task.title}</span>
      </label>
      {#if task.due_date}<time class="muted">{task.due_date}</time>{/if}
      <button class="muted" onclick={() => run(() => deleteTask(task.id))}>Delete</button>
    </li>
  {/each}
</ul>

<style>
  form {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
  }

  .title {
    flex: 1;
    min-width: 0;
  }

  li {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  label {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
  }

  li button {
    background: none;
    font-size: 12px;
  }

  .done span {
    text-decoration: line-through;
    color: var(--muted);
  }
</style>
