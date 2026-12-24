<script lang="ts">
  import type { Task } from "./api";
  import { dueState, dueTones } from "./data.svelte";

  let { task }: { task: Task } = $props();

  const state = $derived(dueState(task));
  const label = $derived(
    state === "today"
      ? "Today"
      : // Noon avoids the date shifting across time zones.
        new Date(`${task.due_date}T12:00`).toLocaleDateString(undefined, {
          month: "short",
          day: "numeric",
        }),
  );
</script>

{#if task.due_date}
  <time class="tag" datetime={task.due_date} style:--tone={state && `var(${dueTones[state]})`}>
    {label}
  </time>
{/if}
