import { useId } from "react";

function Field() {
  const id = useId();
  return <input id={id} name="id" />;
}
// const a = <input id="email" />;
const text = '<input id="email" />';
