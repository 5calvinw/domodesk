<script lang="ts">
  import { deleteTask } from "./api";
  import { data, dueState, endOf, moveTask, sync, type Due } from "./data.svelte";
  import DueTag from "./DueTag.svelte";
  import Icon from "./Icon.svelte";

  let { due }: { due: Due } = $props();

  const tasks = $derived(
    data.tasks
      .filter((t) => dueState(t) === due)
      .sort((a, b) => a.due_date!.localeCompare(b.due_date!)),
  );
</script>

{#if data.status === "connected" && tasks.length === 0}
  <p class="muted message">Nothing here.</p>
{/if}

<ul>
  {#each tasks as task (task.id)}
    <li class="row">
      <label>
        <input type="checkbox" onchange={() => moveTask(task, "done", endOf("done"))} />
        <span>{task.title}</span>
      </label>
      <DueTag {task} />
      <button class="remove" aria-label="Delete task" onclick={() => sync(() => deleteTask(task.id))}>
        <Icon name="trash" />
      </button>
    </li>
  {/each}
</ul>

<style>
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
