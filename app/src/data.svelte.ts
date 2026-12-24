import { listNotes, listTasks, type Note, type Task } from "./api";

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

export type Due = "overdue" | "today" | "upcoming";

export function dueState(task: Task): Due | null {
  if (!task.due_date || task.done) return null;
  if (task.due_date === data.today) return "today";
  return task.due_date < data.today ? "overdue" : "upcoming";
}

function localDate() {
  const now = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
