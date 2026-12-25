import { invoke } from "@tauri-apps/api/core";

export interface Note {
  id: string;
  body: string;
  created_at: number;
  updated_at: number;
}

export type Status = "todo" | "doing" | "done";

export interface Task {
  id: string;
  title: string;
  /** YYYY-MM-DD */
  due_date: string | null;
  status: Status;
  /** Order within the column, lowest first. */
  position: number;
  created_at: number;
  updated_at: number;
  description: string;
  checklist: ChecklistItem[];
  links: Link[];
}

export interface ChecklistItem {
  text: string;
  done: boolean;
}

export interface Link {
  /** Shown instead of the address, unless it's empty. */
  name: string;
  url: string;
}

/** The server keeps any details that are left out. */
export type TaskInput = Pick<Task, "id" | "title" | "due_date" | "status" | "position"> &
  Partial<Pick<Task, "description" | "checklist" | "links">>;

export interface Settings {
  server_url: string;
  has_token: boolean;
  /** Why the quick capture hotkey isn't working, if it isn't. */
  hotkey_error: string | null;
  /** Quick notes waiting to reach the server. */
  unsent: number;
}

// Requests go through Rust, which keeps the token out of the web page.
const request = <T>(method: string, path: string, body?: unknown) =>
  invoke<T>("api", { method, path, body });

export const listNotes = () => request<Note[]>("GET", "/v1/notes");
export const saveNote = (id: string, body: string) =>
  request<Note>("PUT", `/v1/notes/${id}`, { body });
export const deleteNote = (id: string) => request<null>("DELETE", `/v1/notes/${id}`);

export const listTasks = () => request<Task[]>("GET", "/v1/tasks");
export const saveTask = (task: TaskInput) =>
  request<Task>("PUT", `/v1/tasks/${task.id}`, task);
export const deleteTask = (id: string) => request<null>("DELETE", `/v1/tasks/${id}`);

export interface CalendarStatus {
  /** The server has been given a Google client. */
  configured: boolean;
  /** Someone has signed in with it. */
  connected: boolean;
}

/**
 * `start` and `end` are YYYY-MM-DD for all-day events, and full times otherwise.
 * An all-day event ends on the day after its last one.
 */
export interface EventInput {
  title: string;
  start: string;
  end: string;
  all_day: boolean;
}

export interface CalendarEvent extends EventInput {
  calendar: string;
  color: string;
  link: string;
}

export const calendarStatus = () => request<CalendarStatus>("GET", "/v1/calendar");
export const listEvents = (from: string, to: string) =>
  request<CalendarEvent[]>("GET", `/v1/calendar/events?${new URLSearchParams({ from, to })}`);
export const saveEvent = (id: string, event: EventInput) =>
  request<null>("PUT", `/v1/calendar/events/${id}`, event);
/** Opens the browser, and comes back once signed in. */
export const connectGoogle = () => invoke<void>("connect_google");
export const disconnectGoogle = () => request<null>("DELETE", "/v1/calendar");
/** Opens a web page in the browser. */
export const openLink = (url: string) => invoke<void>("open_link", { url });

export const getSettings = () => invoke<Settings>("get_settings");
/** A blank token keeps the saved one. */
export const saveSettings = (serverUrl: string, token: string) =>
  invoke<void>("save_settings", { serverUrl, token });

/** The version waiting to be installed, if there is one. */
export const updateVersion = () => invoke<string | null>("update_version");
/** Restarts the app, so this only comes back if it fails. */
export const installUpdate = () => invoke<void>("install_update");

export const capture = (body: string) => invoke<void>("capture", { body });
export const closeCapture = () => invoke<void>("close_capture");
