<script lang="ts">
  import Facts from "../components/Facts.svelte";
  import Icon from "../components/Icon.svelte";
  import Loaded from "../components/Loaded.svelte";
  import Shell from "../components/Shell.svelte";
  import { versionsView } from "../logic/versions";
  import { around } from "../page/context";

  /** What is installed, and how a new version is installed over it. */
  const { texts } = around().console;
</script>

<Shell title={$texts.say("versions.title")} section={{ icon: "package", key: "versions" }}>
  <Loaded name="getVersions">
    {#snippet children(versions)}
      {@const view = versionsView(versions, $texts)}
      <div class="split">
        <section class="stack-16">
          <div class="stack-4">
            <h2 class="as-title">{view.title}</h2>
            <p class="muted">{view.installed}</p>
          </div>
          <Facts facts={view.parts} />
        </section>
        <section class="stack-16">
          <h2>{$texts.say("versions.how")}</h2>
          <ol class="numbers">{#each view.steps as step, index (index)}<li><p>{step}</p></li>{/each}</ol>
          <p class="small muted">{$texts.say("versions.kept")}</p>
          <div class="buttons">
            <a class="button plain" href={view.download} target="_blank" rel="noopener noreferrer">
              <Icon name="external-link" /><span class="words">{$texts.say("versions.download")}</span>
            </a>
          </div>
        </section>
      </div>
    {/snippet}
  </Loaded>
</Shell>
