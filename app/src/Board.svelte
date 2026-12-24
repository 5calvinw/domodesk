<script lang="ts">
  import { deleteTask, saveTask, type Status, type Task } from "./api";
  import { data, endOf, moveTask, sync } from "./data.svelte";
  import DueTag from "./DueTag.svelte";
  import Icon from "./Icon.svelte";

  const columns: { status: Status; label: string; dot: string }[] = [
    { status: "todo", label: "To do", dot: "--blue" },
    { status: "doing", label: "Doing", dot: "--accent" },
    { status: "done", label: "Done", dot: "--green" },
  ];

  let title = $state("");
  let date = $state("");
  let partialDate = $state(false);
  let board: HTMLElement;
  /** A card being pressed. It only counts as a drag once the pointer has moved. */
  let press: { task: Task; x: number; y: number; box: DOMRect } | null = null;
  let dragged = $state<Task | null>(null);
  let ghost = $state({ x: 0, y: 0, width: 0 });
  /** Where the dragged card would land: before this card, or last if null. */
  let target = $state<{ status: Status; before: string | null } | null>(null);

  const inColumn = (status: Status) => data.tasks.filter((t) => t.status === status);

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const task = {
      id: crypto.randomUUID(),
      title: title.trim(),
      due_date: date || null,
      status: "todo" as const,
      position: endOf("todo"),
    };
    if (task.title && (await sync(() => saveTask(task)))) {
      title = date = "";
      partialDate = false;
    }
  }

  // Pointer events rather than HTML drag and drop, which the web engines on
  // Windows, macOS and Linux each deliver differently.
  function pointerDown(event: PointerEvent & { currentTarget: HTMLElement }, task: Task) {
    if (event.button !== 0 || (event.target as Element).closest("button")) return;
    const box = event.currentTarget.getBoundingClientRect();
    press = { task, x: event.clientX, y: event.clientY, box };
  }

  function pointerMove(event: PointerEvent) {
    if (!press) return;
    const dx = event.clientX - press.x;
    const dy = event.clientY - press.y;
    if (!dragged) {
      if (Math.hypot(dx, dy) < 5) return;
      dragged = press.task;
      // Keeps the drag going if the pointer leaves the window.
      board.setPointerCapture(event.pointerId);
    }
    ghost = { x: press.box.left + dx, y: press.box.top + dy, width: press.box.width };
    target = findTarget(event.clientX, event.clientY);
  }

  function findTarget(x: number, y: number) {
    for (const column of board.querySelectorAll<HTMLElement>("[data-status]")) {
      const box = column.getBoundingClientRect();
      if (x < box.left || x >= box.right || y < box.top || y >= box.bottom) continue;
      const next = [...column.querySelectorAll<HTMLElement>("[data-id]")].find((card) => {
        const { top, height } = card.getBoundingClientRect();
        return card.dataset.id !== dragged!.id && y < top + height / 2;
      });
      return { status: column.dataset.status as Status, before: next?.dataset.id ?? null };
    }
    return null;
  }

  function drop() {
    if (dragged && target) {
      const { status, before } = target;
      const others = inColumn(status).filter((t) => t.id !== dragged!.id);
      const index = others.findIndex((t) => t.id === before);
      let position = endOf(status);
      if (index === 0) position = others[0].position - 1;
      if (index > 0) position = (others[index - 1].position + others[index].position) / 2;
      moveTask(dragged, status, position);
    }
    stopDragging();
  }

  function stopDragging() {
    press = dragged = target = null;
  }
</script>

<svelte:window
  onpointermove={pointerMove}
  onpointerup={drop}
  onpointercancel={stopDragging}
  onkeydown={(e) => e.key === "Escape" && stopDragging()}
/>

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
<div class={["board", { dragging: dragged }]} bind:this={board}>
  {#each columns as { status, label, dot }, i (status)}
    {@render column(status, label, dot, columns[i - 1], columns[i + 1])}
  {/each}
</div>

{#if dragged}
  <div
    class="ghost"
    style:width="{ghost.width}px"
    style:transform="translate({ghost.x}px, {ghost.y}px)"
  >
    <p>{dragged.title}</p>
  </div>
{/if}

{#snippet column(
  status: Status,
  label: string,
  dot: string,
  previous?: (typeof columns)[number],
  next?: (typeof columns)[number],
)}
  <section
    aria-label={label}
    class={{ over: target?.status === status }}
    data-status={status}
  >
    <h2><i style:background="var({dot})"></i>{label}<b>{inColumn(status).length}</b></h2>
    <ul>
      {#each inColumn(status) as task (task.id)}
        <!-- Dragging is for the mouse; the arrow buttons do the same from the keyboard. -->
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
        <li
          data-id={task.id}
          class={{
            dragged: dragged?.id === task.id,
            before: target?.status === status && target.before === task.id,
          }}
          onpointerdown={(e) => pointerDown(e, task)}
          onmousedown={(e) => e.preventDefault() /* or the drag would select text */}
        >
          <p class={{ muted: status === "done" }}>{task.title}</p>
          <footer>
            <DueTag {task} />
            <div class="actions">
              {#each [previous, next] as to, side}
                {#if to}
                  <button
                    aria-label="Move to {to.label}"
                    onclick={() => moveTask(task, to.status, endOf(to.status))}
                  >
                    <Icon name={side ? "right" : "left"} />
                  </button>
                {/if}
              {/each}
              <button aria-label="Delete task" onclick={() => sync(() => deleteTask(task.id))}>
                <Icon name="trash" />
              </button>
            </div>
          </footer>
        </li>
      {/each}
      {#if target?.status === status && target.before === null}
        <li class="end" aria-hidden="true"></li>
      {/if}
    </ul>
  </section>
{/snippet}

<style>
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

  .board {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(3, minmax(170px, 1fr));
    min-height: 0;
    overflow-x: auto;
    user-select: none;
    -webkit-user-select: none;
  }

  section {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--line);
  }

  section:last-child {
    border: 0;
  }

  .over {
    background: #1b1b1b;
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 12px 14px 8px;
    font-size: 13px;
    font-weight: 500;
  }

  i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  b {
    color: var(--muted);
    font-weight: 400;
  }

  ul {
    flex: 1;
    overflow-y: auto;
    padding: 4px 10px 16px;
  }

  li,
  .ghost {
    padding: 10px 8px 8px 12px;
    border: 1px solid #333;
    border-radius: 8px;
    background: #212121;
    cursor: grab;
  }

  li {
    position: relative;
    margin-bottom: 8px;
  }

  .ghost {
    position: fixed;
    inset: 0 auto auto 0;
    border-color: #555;
    box-shadow: 0 8px 24px #0009;
    pointer-events: none;
  }

  .dragging,
  .dragging li {
    cursor: grabbing;
  }

  li:hover {
    border-color: #4a4a4a;
  }

  .dragged {
    opacity: 0.4;
  }

  /* The line showing where a dragged card will land. */
  .before::before {
    content: "";
    position: absolute;
    inset: -6px 0 auto;
    height: 2px;
    border-radius: 2px;
    background: var(--accent);
  }

  .end {
    height: 2px;
    margin: -3px 0 0;
    padding: 0;
    border: 0;
    background: var(--accent);
  }

  p {
    overflow-wrap: anywhere;
  }

  footer {
    display: flex;
    align-items: center;
    min-height: 24px;
    margin-top: 6px;
  }

  .actions {
    display: flex;
    margin-left: auto;
    opacity: 0;
  }

  li:hover .actions,
  li:focus-within .actions {
    opacity: 1;
  }

  .actions button {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    color: var(--muted);
  }

  .actions button:hover {
    background: #333;
    color: var(--text);
  }
</style>
