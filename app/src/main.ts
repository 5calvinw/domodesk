import { getCurrentWindow } from "@tauri-apps/api/window";
import { mount } from "svelte";
import "./app.css";

// Loaded separately so the quick capture box only pulls in what it needs.
const { default: Root } =
  getCurrentWindow().label === "capture"
    ? await import("./Capture.svelte")
    : await import("./App.svelte");

mount(Root, { target: document.getElementById("app")! });
