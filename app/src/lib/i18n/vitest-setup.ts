// Preloads the default English catalog before vitest tests render Svelte components.
import { loadLanguage } from "./current.svelte";

await loadLanguage("en");
