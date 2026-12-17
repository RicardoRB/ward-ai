// <input ref="field" /> in a comment
const text = "this.refs.field";
const first = <input ref={fieldRef} />;
const second = <input ref={(node) => keep(node)} />;
const third = <input name="ref" />;
function focus() {
  fieldRef.current.focus();
}
