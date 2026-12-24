<script lang="ts">
  import { onMount } from "svelte";
  import { openEvent, saveEvent, type CalendarEvent, type Task } from "./api";
  import { addDays, calendar, clock } from "./calendar.svelte";
  import { dateKey, dueState, dueTones } from "./data.svelte";
  import Icon from "./Icon.svelte";

  type Props = {
    day: Date;
    events: CalendarEvent[];
    deadlines: Task[];
    /** Reloads the calendar after an event is added. */
    reload: () => Promise<void>;
    onclose: () => void;
  };
  let { day, events, deadlines, reload, onclose }: Props = $props();

  let dialog: HTMLDialogElement;
  // Kept until the event is saved, so trying again can't add it twice.
  let id = crypto.randomUUID();
  let title = $state("");
  let allDay = $state(false);
  let start = $state("09:00");
  let end = $state("10:00");
  let saving = $state(false);
  let error = $state("");
  const overnight = $derived(!allDay && !!start && !!end && end <= start);

  const at = (date: Date, time: string) =>
    new Date(`${dateKey(date)}T${time}`).toISOString();

  function startChanged() {
    if (!start) return;
    const [hour, minute] = start.split(":");
    end = `${String((+hour + 1) % 24).padStart(2, "0")}:${minute}`;
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    if (!title.trim() || saving) return;
    saving = true;
    error = "";
    try {
      const next = addDays(day, 1);
      await saveEvent(id, {
        title: title.trim(),
        all_day: allDay,
        start: allDay ? dateKey(day) : at(day, start),
        end: allDay ? dateKey(next) : at(overnight ? next : day, end),
      });
      id = crypto.randomUUID();
      title = "";
      await reload();
    } catch (e) {
      error = String(e);
    }
    saving = false;
  }

  const open = (link: string) => openEvent(link).catch((e) => (error = String(e)));

  onMount(() => dialog.showModal());
</script>

<dialog bind:this={dialog} {onclose} aria-labelledby="day">
  <header>
    <h2 id="day">
      {day.toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" })}
    </h2>
    <button class="close" aria-label="Close" onclick={() => dialog.close()}>
      <Icon name="close" />
    </button>
  </header>

  <ul>
    {#each deadlines as task (task.id)}
      <li class="deadline" style:--tone="var({dueTones[dueState(task)!]})">
        <Icon name="flag" />
        <p>{task.title}</p>
        <span class="tag">{dueState(task) === "overdue" ? "Overdue" : "Deadline"}</span>
      </li>
    {/each}
    {#each events as event}
      <li>
        <button class="event" title="Open in Google Calendar" onclick={() => open(event.link)}>
          <i style:background={event.color || "var(--muted)"}></i>
          <p>
            {event.title}
            <small>
              {event.all_day ? "All day" : `${clock(event.start)} – ${clock(event.end)}`}
              · {event.calendar}
            </small>
          </p>
        </button>
      </li>
    {:else}
      {#if !deadlines.length}<li class="muted">Nothing on this day.</li>{/if}
    {/each}
  </ul>

  {#if calendar.google?.connected}
    <form onsubmit={add}>
      <!-- svelte-ignore a11y_autofocus -->
      <input
        class="field"
        bind:value={title}
        placeholder="New event"
        aria-label="New event"
        autofocus
      />
      <div>
        {#if !allDay}
          <input
            class="field"
            type="time"
            bind:value={start}
            onchange={startChanged}
            aria-label="Starts"
            required
          />
          <span class="muted">to</span>
          <input class="field" type="time" bind:value={end} aria-label="Ends" required />
        {/if}
        <label><input type="checkbox" bind:checked={allDay} /> All day</label>
        <button class="button" disabled={saving}>{saving ? "Adding…" : "Add"}</button>
      </div>
      {#if overnight}<p class="muted">Ends the next day.</p>{/if}
    </form>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</dialog>

<style>
  dialog {
    width: min(440px, calc(100vw - 32px));
    max-height: calc(100vh - 32px);
    padding: 16px;
    border: 1px solid var(--edge);
    border-radius: 12px;
    background: var(--sidebar);
    color: var(--text);
  }

  dialog::backdrop {
    background: #0009;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 500;
  }

  .close {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    color: var(--muted);
  }

  .close:hover {
    background: var(--raised);
    color: var(--text);
  }

  ul {
    display: grid;
    gap: 4px;
    margin: 12px 0;
  }

  p {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .deadline,
  .event {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 8px;
    border-radius: 7px;
    text-align: left;
  }

  .deadline {
    background: color-mix(in srgb, var(--tone) 15%, var(--bg));
    color: var(--tone);
  }

  .deadline .tag {
    border-color: currentColor;
    background: none;
    color: inherit;
  }

  .event:hover {
    background: var(--raised);
  }

  i {
    flex: none;
    width: 8px;
    height: 8px;
    margin: 0 4px;
    border-radius: 50%;
  }

  small {
    display: block;
    color: var(--muted);
    font-size: 12px;
  }

  form {
    display: grid;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }

  form div {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  [type="checkbox"] {
    accent-color: var(--accent);
  }

  form .button {
    margin-left: auto;
  }
</style>
