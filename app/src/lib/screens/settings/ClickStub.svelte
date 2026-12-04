<!-- A test double of LinkButton: it runs its action while it renders, so that a test with a
     server render sees what each link does. Only `links.test.ts` uses it. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    onclick: (event: MouseEvent) => void;
    children: Snippet;
  }

  let { onclick, children }: Props = $props();

  // svelte-ignore state_referenced_locally
  onclick({ currentTarget: null } as unknown as MouseEvent);
</script>

{@render children()}
