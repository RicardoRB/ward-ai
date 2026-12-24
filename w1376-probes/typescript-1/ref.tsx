import { onMount } from "solid-js"

export function Field(props: { names: string[] }) {
  let input: HTMLInputElement | undefined
  onMount(() => input?.focus())
  return (
    <ul>
      <input ref={input} />
      {props.names.map((name) => <li>{name}</li>)}
    </ul>
  )
}
