<script lang="ts">
  import { capture, closeCapture } from "./api";

  let body = $state("");
  let error = $state("");

  async function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      await closeCapture();
    } else if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      if (!body.trim()) return closeCapture();
      try {
        // Rust closes this window once the note is safely on disk.
        await capture(body.trim());
      } catch (e) {
        error = String(e);
      }
    }
  }
</script>

<!-- svelte-ignore a11y_autofocus -->
<textarea
  bind:value={body}
  {onkeydown}
  autofocus
  aria-label="Quick note"
  placeholder="Write a note"
></textarea>
<footer class={error ? "error" : "muted"} role={error ? "alert" : undefined}>
  {error || "Enter to save, Shift+Enter for a new line, Esc to cancel"}
</footer>

<style>
  :global(#app) {
    display: flex;
    flex-direction: column;
    height: 100vh;
    border: 1px solid var(--edge);
  }

  textarea {
    flex: 1;
    padding: 14px 16px;
    font-size: 16px;
    outline: none;
  }

  footer {
    padding: 8px 16px;
    border-top: 1px solid var(--line);
    background: var(--sidebar);
    font-size: 12px;
  }
</style>
