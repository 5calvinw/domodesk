<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { getSettings } from "./api";
  import { data, dueState, sync } from "./data.svelte";
  import Board from "./Board.svelte";
  import Calendar from "./Calendar.svelte";
  import DueList from "./DueList.svelte";
  // Not inlined: the CSP blocks data: images.
  import logo from "../icon.svg?no-inline";
  import Icon, { type IconName } from "./Icon.svelte";
  import Notes from "./Notes.svelte";
  import Settings from "./Settings.svelte";
  import TaskDialog from "./TaskDialog.svelte";
  import UpdateButton from "./UpdateButton.svelte";

  type View = "notes" | "tasks" | "calendar" | "overdue" | "today" | "upcoming" | "settings";
  type Item = { view: View; label: string; icon?: IconName; dot?: string; count?: number };

  let view = $state<View>("notes");
  let ready = $state(false);
  let width = $state(0);
  const narrow = $derived(width <= 600);

  const due = (state: string) => data.tasks.filter((t) => dueState(t) === state).length;
  const main = $derived<Item[]>([
    { view: "notes", label: "Notes", icon: "note", count: data.notes.length },
    { view: "tasks", label: "Tasks", icon: "task", count: data.tasks.filter((t) => t.status !== "done").length },
    { view: "calendar", label: "Calendar", icon: "calendar" },
  ]);
  const dates = $derived<Item[]>([
    { view: "overdue", label: "Overdue", dot: "--red", count: due("overdue") },
    { view: "today", label: "Today", dot: "--accent", count: due("today") },
    { view: "upcoming", label: "Upcoming", dot: "--purple", count: due("upcoming") },
  ]);
  const settings: Item = { view: "settings", label: "Settings", icon: "settings" };
  const title = $derived([...main, ...dates, settings].find((i) => i.view === view)!.label);
  const status = { connecting: "Connecting", connected: "Connected", unsynced: "Not synced" };

  onMount(() => {
    getSettings().then((s) => {
      if (s.server_url && s.has_token) sync();
      else {
        view = "settings";
        data.status = "unsynced";
      }
      ready = true;
    });
    // Sent when a quick note reaches the server.
    const unlisten = listen("notes-changed", () => sync());
    return () => unlisten.then((stop) => stop());
  });
</script>

<svelte:window bind:innerWidth={width} onfocus={() => ready && view !== "settings" && sync()} />

{#snippet link(item: Item)}
  <button
    class="link"
    title={narrow ? item.label : undefined}
    aria-label={item.label}
    aria-current={view === item.view ? "page" : undefined}
    onclick={() => (view = item.view)}
  >
    {#if item.icon}<Icon name={item.icon} />{:else}
      <i class="dot" style:background="var({item.dot})"></i>
    {/if}
    <span>{item.label}</span>
    {#if item.count}<b>{item.count}</b>{/if}
  </button>
{/snippet}

<nav>
  <header>
    <img class="logo" src={logo} alt="" />
    <div class="brand">Domodesk<small>Notes and tasks</small></div>
  </header>
  <section>{#each main as item (item.view)}{@render link(item)}{/each}</section>
  <section>
    <h2>Due</h2>
    {#each dates as item (item.view)}{@render link(item)}{/each}
  </section>
  <section class="last"><UpdateButton />{@render link(settings)}</section>
</nav>

<main>
  <header>
    <h1>{title}</h1>
    <span class="status" role="status">
      <i class="dot {data.status}"></i>{status[data.status]}
    </span>
  </header>
  {#if data.error && view !== "settings"}
    <p class="error message" role="alert">{data.error}</p>
  {/if}
  {#if ready}
    {#if view === "notes"}<Notes />
    {:else if view === "tasks"}<Board />
    {:else if view === "calendar"}<Calendar />
    {:else if view === "settings"}<Settings />
    {:else}<DueList due={view} />{/if}
  {/if}
</main>

{#if data.openTask}
  {#key data.openTask.id}<TaskDialog task={data.openTask} />{/key}
{/if}

<style>
  :global(#app) {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    height: 100vh;
  }

  nav {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    border-right: 1px solid var(--line);
    background: var(--sidebar);
    user-select: none;
  }

  nav header {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 56px;
    flex: none;
    padding: 0 12px;
    border-bottom: 1px solid var(--line);
  }

  .logo {
    flex: none;
    width: 36px;
    height: 36px;
    margin: 0 -2px; /* The icon has a transparent edge. */
  }

  .brand {
    line-height: 1.25;
    font-weight: 500;
  }

  small {
    display: block;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  section {
    display: grid;
    gap: 2px;
    padding: 12px;
    border-bottom: 1px solid var(--line);
  }

  .last {
    margin-top: auto;
    border: 0;
  }

  h2 {
    margin: 0 0 4px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 400;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .link {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 8px;
    border: 1px solid transparent;
    border-radius: 7px;
    color: var(--muted);
    text-align: left;
  }

  .link span {
    flex: 1;
  }

  .link:hover {
    color: var(--text);
  }

  .link[aria-current] {
    border-color: var(--edge);
    background: var(--raised);
    color: var(--text);
  }

  b {
    min-width: 24px;
    padding: 0 6px;
    border: 1px solid var(--edge);
    border-radius: 99px;
    background: var(--hover);
    color: var(--text);
    font-size: 12px;
    font-weight: 400;
    line-height: 16px;
    text-align: center;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    margin: 0 4px;
    border-radius: 50%;
    background: var(--muted);
  }

  main {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
  }

  main > header {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: none;
    height: 56px;
    padding: 0 16px;
    border-bottom: 1px solid var(--line);
  }

  h1 {
    font-size: 16px;
    font-weight: 500;
  }

  .status {
    display: flex;
    align-items: center;
    padding: 0 9px 0 3px;
    border: 1px solid var(--edge);
    border-radius: 99px;
    background: var(--raised);
    font-size: 12px;
    line-height: 18px;
  }

  .dot.connected {
    background: #1fc99a;
  }

  .dot.unsynced {
    background: var(--red);
  }

  /* Narrow window: icons only. */
  @media (max-width: 600px) {
    :global(#app) {
      grid-template-columns: 57px minmax(0, 1fr);
    }

    .brand,
    .link span,
    .link b,
    h2 {
      display: none;
    }
  }
</style>
