<script lang="ts">
  import { addDays, byTime, calendar, clock, isOn, loadCalendar, monthDays } from "./calendar.svelte";
  import { data, dateKey, dueState, dueTones } from "./data.svelte";
  import DayDialog from "./DayDialog.svelte";
  import GoogleConnect from "./GoogleConnect.svelte";
  import Icon from "./Icon.svelte";

  const CHIP = 22;

  let month = $state(new Date());
  let selected = $state<Date | null>(null);
  let gridHeight = $state(0);

  const days = $derived(monthDays(month, firstWeekday()));
  type Cell = (typeof cells)[number];

  /** How many lines fit under the day number. */
  const room = $derived(Math.max(1, Math.floor((gridHeight / (days.length / 7) - 34) / CHIP)));
  const cells = $derived(
    days.map((date) => {
      const key = dateKey(date);
      // Finished tasks have no due state, so they drop off.
      const deadlines = data.tasks.filter((t) => t.due_date === key && dueState(t));
      const events = calendar.events.filter((e) => isOn(e, key)).sort(byTime);
      const total = deadlines.length + events.length;
      return { date, key, deadlines, events, total, shown: total > room ? room - 1 : total };
    }),
  );
  const open = $derived(selected && cells.find((c) => c.key === dateKey(selected!)));

  const load = () => loadCalendar(days[0], addDays(days[days.length - 1], 1));
  $effect(() => {
    load();
  });

  const move = (months: number) =>
    (month = new Date(month.getFullYear(), month.getMonth() + months, 1));

  function openToday() {
    month = new Date();
    selected = new Date();
  }

  /** 0 is Sunday. Follows the computer's region where the web engine knows it. */
  function firstWeekday() {
    type WithWeek = Intl.Locale & {
      getWeekInfo?: () => { firstDay: number };
      weekInfo?: { firstDay: number };
    };
    const locale = new Intl.Locale(navigator.language) as WithWeek;
    return ((locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay ?? 1) % 7;
  }

  function describe({ date, deadlines, events }: Pick<Cell, "date" | "deadlines" | "events">) {
    const parts = [date.toLocaleDateString(undefined, { month: "long", day: "numeric" })];
    if (deadlines.length) parts.push(`deadlines: ${deadlines.map((t) => t.title).join(", ")}`);
    if (events.length) parts.push(`events: ${events.map((e) => e.title).join(", ")}`);
    return parts.join("; ");
  }
</script>

<svelte:window onfocus={load} />

<div class="composer">
  <h2>{month.toLocaleDateString(undefined, { month: "long", year: "numeric" })}</h2>
  <button class="arrow" aria-label="Previous month" onclick={() => move(-1)}>
    <Icon name="left" />
  </button>
  <button class="arrow" aria-label="Next month" onclick={() => move(1)}><Icon name="right" /></button>
  <button class="button" onclick={() => (month = new Date())}>Today</button>
  {#if calendar.google?.connected}
    <button class="button new" onclick={openToday}>New event</button>
  {/if}
</div>

{#if calendar.google && !calendar.google.connected}
  <div class="composer connect"><GoogleConnect onconnected={load} /></div>
{/if}
{#if calendar.error}<p class="error message" role="alert">{calendar.error}</p>{/if}

<div class="weekdays muted" aria-hidden="true">
  {#each days.slice(0, 7) as day}
    <span>{day.toLocaleDateString(undefined, { weekday: "short" })}</span>
  {/each}
</div>
<div class="grid" bind:clientHeight={gridHeight}>
  {#each cells as cell (cell.key)}
    {@render day(cell)}
  {/each}
</div>

{#snippet day({ date, key, deadlines, events, total, shown }: Cell)}
  <button
    class={["day", { other: date.getMonth() !== month.getMonth() }]}
    aria-label={describe({ date, deadlines, events })}
    aria-current={key === data.today ? "date" : undefined}
    onclick={() => (selected = date)}
  >
    <b>{date.getDate()}</b>
    {#each deadlines.slice(0, shown) as task (task.id)}
      <span class="chip deadline" style:--tone="var({dueTones[dueState(task)!]})">
        <Icon name="flag" /><span>{task.title}</span>
      </span>
    {/each}
    {#each events.slice(0, Math.max(0, shown - deadlines.length)) as event}
      <span class="chip">
        <i style:background={event.color || "var(--muted)"}></i>
        <span>
          {#if !event.all_day && dateKey(new Date(event.start)) === key}
            <small>{clock(event.start)}</small>
          {/if}
          {event.title}
        </span>
      </span>
    {/each}
    {#if total > shown}
      <!-- Keeps a deadline marked even when there's no room for its name. -->
      <span
        class={["chip", "more", { late: deadlines.length > shown }]}
        style:--tone={deadlines.length > shown
          ? `var(${dueTones[dueState(deadlines[shown])!]})`
          : null}
      >
        {#if deadlines.length > shown}<Icon name="flag" />{/if}
        <span>{shown ? `+${total - shown} more` : total}</span>
      </span>
    {/if}
  </button>
{/snippet}

{#if open}
  <DayDialog
    day={open.date}
    events={open.events}
    deadlines={open.deadlines}
    reload={load}
    onclose={() => (selected = null)}
  />
{/if}

<style>
  h2 {
    min-width: 130px;
    margin: 0;
    font-size: 14px;
    font-weight: 500;
  }

  .arrow {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 6px;
    color: var(--muted);
  }

  .arrow:hover {
    background: var(--raised);
    color: var(--text);
  }

  .new {
    margin-left: auto;
  }

  .connect {
    flex-wrap: wrap;
  }

  .weekdays,
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
  }

  .weekdays {
    flex: none;
    border-bottom: 1px solid var(--line);
    font-size: 12px;
    line-height: 24px;
  }

  .weekdays span {
    padding: 0 8px;
  }

  .grid {
    flex: 1;
    grid-auto-rows: minmax(58px, 1fr);
  }

  .day {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    overflow: hidden;
    padding: 4px;
    border: solid var(--line);
    border-width: 0 1px 1px 0;
    text-align: left;
  }

  .day:hover {
    background: var(--hover);
  }

  .day:focus-visible {
    outline-offset: -2px;
  }

  .other {
    opacity: 0.45;
  }

  b {
    flex: none;
    min-width: 22px;
    height: 22px;
    padding: 0 4px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 400;
    line-height: 22px;
    text-align: center;
    align-self: start;
  }

  [aria-current] b {
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }

  .chip {
    display: flex;
    flex: none;
    align-items: center;
    gap: 4px;
    height: 20px;
    padding: 0 4px;
    border-radius: 5px;
    font-size: 12px;
  }

  .chip span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chip :global(svg) {
    width: 12px;
    height: 12px;
  }

  .deadline {
    border: 1px solid color-mix(in srgb, var(--tone) 45%, var(--bg));
    background: color-mix(in srgb, var(--tone) 20%, var(--bg));
    color: var(--tone);
    font-weight: 500;
  }

  .more {
    color: var(--muted);
  }

  .more.late {
    color: var(--tone);
  }

  i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }

  small {
    color: var(--muted);
    font-size: 11px;
  }
</style>
