import { component$, useVisibleTask$, useTask$ } from "@builder.io/qwik";

export default component$(() => {
  useVisibleTask$(() => {
    start();
  });
  return null;
});
