<script lang="ts">
  /** YYYY-MM-DD, or empty. */
  let { value = $bindable() }: { value: string } = $props();
  let partial = $state(false);
</script>

<!-- WebKit shows today's date in an empty date input, as if it were set. -->
<div class={{ empty: !value && !partial }}>
  <input
    class="field"
    type="date"
    bind:value
    aria-label="Due date"
    onblur={(e) => (partial = e.currentTarget.validity.badInput)}
  />
  <span class="muted" aria-hidden="true">Due date</span>
</div>

<style>
  div {
    position: relative;
  }

  .field {
    width: 148px;
  }

  span {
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
</style>
