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
  placeholder="Enter to save, Shift+Enter for a new line, Esc to cancel"
></textarea>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
  textarea {
    display: block;
    width: 100%;
    height: 100vh;
    padding: 16px;
    border-radius: 0;
    background: var(--bg);
    font-size: 16px;
    outline: none;
  }

  p {
    position: fixed;
    inset: auto 16px 8px;
    margin: 0;
  }
</style>
