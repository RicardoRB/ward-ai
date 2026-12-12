function title() {
  return $localize`Title`;
}
const label = () => $localize`Label`;
function withDefault(text = $localize`Default`) {
  return text;
}
class Box {
  readonly caption = $localize`Caption`;
  show() {
    return $localize`Show`;
  }
}
// const x = $localize`Comment`; in a comment
const text = "const x = $localize`String`;";
