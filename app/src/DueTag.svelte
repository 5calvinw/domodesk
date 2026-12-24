<script lang="ts">
  import type { Task } from "./api";
  import { dueState } from "./data.svelte";

  let { task }: { task: Task } = $props();

  const tones = { overdue: "--red", today: "--orange", upcoming: "--blue" };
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
  <time class="tag" datetime={task.due_date} style:--tone={state && `var(${tones[state]})`}>
    {label}
  </time>
{/if}
