import { component$ } from "@builder.io/qwik";

export default component$(() => {
  return <div class={{ active: true }} id="classlist">x</div>;
});
// const a = <div classlist={{ a: true }} />;
const text = "<div classlist={{ a: true }} />";
