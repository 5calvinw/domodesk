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
      <input
        type="checkbox"
        aria-label="Finish {task.title}"
        onchange={() => moveTask(task, "done", endOf("done"))}
      />
      <button class="name" onclick={() => (data.openTask = task)}>{task.title}</button>
      <DueTag {task} />
      <button class="remove" aria-label="Delete task" onclick={() => sync(() => deleteTask(task.id))}>
        <Icon name="trash" />
      </button>
    </li>
  {/each}
</ul>

<style>
  .name {
    flex: 1;
    min-width: 0;
    padding: 10px 0;
    overflow-wrap: anywhere;
    text-align: left;
  }
</style>
