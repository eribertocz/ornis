<script lang="ts">
  import Still from "../components/Still.svelte";
  import { around } from "../page/context";

  /** The session is not closed yet: nothing of the installation stays in sight meanwhile (ADM-2.6). */
  const { texts } = around().console;
</script>

<Still title={$texts.say("console.account.sign-out")}>
  <p role="status">{$texts.say("console.account.signing-out")}</p>
</Still>
