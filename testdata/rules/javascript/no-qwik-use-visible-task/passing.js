import { component$, useVisibleTask$, useTask$ } from "@builder.io/qwik";

export default component$(() => {
  useTask$(() => {
    start();
  });
  return null;
});
// useVisibleTask$(() => {});
const text = "useVisibleTask$(() => {})";
