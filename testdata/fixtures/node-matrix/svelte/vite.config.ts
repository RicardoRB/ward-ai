import adapter from "@sveltejs/adapter-auto";
import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [
    // Adapter-auto only supports some environments (https://svelte.dev/docs/kit/adapters).
    // Switch it out for a specific adapter when yours is not supported.
    sveltekit({ adapter: adapter(), compilerOptions: { runes: true } })
  ]
});
