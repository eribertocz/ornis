<script lang="ts">
  import Loaded from "../components/Loaded.svelte";
  import ProblemMessage from "../components/ProblemMessage.svelte";
  import Shell from "../components/Shell.svelte";
  import StateMark from "../components/StateMark.svelte";
  import { servicesView } from "../logic/services";
  import { around } from "../page/context";

  /** The state of each piece (ADM-2.3). */
  const { console } = around();
  const { texts } = console;
  let checked = $state("");
</script>

<Shell title={$texts.say("services.title")} lead={checked} section={{ icon: "activity", key: "services" }}>
  <Loaded name="getServices" ontold={(services, present) => (checked = servicesView(services, present, console.pages, $texts).checked)}>
    {#snippet children(services, present)}
      {@const view = servicesView(services, present, console.pages, $texts)}
      <div class:split={view.down.length > 0}>
        {#if view.down.length > 0}
          <div class="stack-16">
            {#each view.down as problem, index (index)}<ProblemMessage {problem} />{/each}
          </div>
        {/if}
        <section class="panel" aria-label={$texts.say("home.services")}>
          <ul class="checks">
            {#each view.services as service, index (index)}
              <li class="check lined" data-state={service.mark}>
                <StateMark mark={service.mark} />
                <div class="words-of">
                  <p class="strong">{service.title}</p>
                  {#if service.name !== ""}<p class="small muted">{service.name}</p>{/if}
                  {#if service.why !== ""}<p class="small">{service.why}</p>{/if}
                </div>
                <span class="end label state">{service.state}</span>
              </li>
            {/each}
          </ul>
        </section>
      </div>
    {/snippet}
  </Loaded>
</Shell>
