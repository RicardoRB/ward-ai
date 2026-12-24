export function Editor() {
  return (
    <div>
      <Panel />
    </div>
  )

  function Panel(props: { ratio?: number }) {
    return <p>{props.ratio}</p>
  }
}
