import { listNotes, listTasks, saveTask, type Note, type Status, type Task } from "./api";

/** Everything loaded from the server, shared by the sidebar and the pages. */
export const data = $state({
  notes: [] as Note[],
  tasks: [] as Task[],
  today: localDate(),
  status: "connecting" as "connecting" | "connected" | "unsynced",
  error: "",
});

/** Runs a change, then reloads so the lists always match the server. */
export async function sync(change?: () => Promise<unknown>) {
  data.today = localDate();
  try {
    await change?.();
    [data.notes, data.tasks] = await Promise.all([listNotes(), listTasks()]);
    data.status = "connected";
    data.error = "";
    return true;
  } catch (e) {
    data.status = "unsynced";
    data.error = String(e);
    return false;
  }
}

/** Moves a task on screen right away, and puts it back if the server refuses. */
export async function moveTask(task: Task, status: Status, position: number) {
  const before = data.tasks;
  data.tasks = before
    .map((t) => (t.id === task.id ? { ...t, status, position } : t))
    .sort((a, b) => a.position - b.position);
  if (!(await sync(() => saveTask({ ...task, status, position })))) data.tasks = before;
}

/** A position after every task in the column. */
export function endOf(status: Status) {
  return Math.max(0, ...data.tasks.filter((t) => t.status === status).map((t) => t.position)) + 1;
}

export type Due = "overdue" | "today" | "upcoming";

export function dueState(task: Task): Due | null {
  if (!task.due_date || task.status === "done") return null;
  if (task.due_date === data.today) return "today";
  return task.due_date < data.today ? "overdue" : "upcoming";
}

function localDate() {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
