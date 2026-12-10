// @flow
match (x) {
  'a' => { f(); }
  'b' => { g(); },
  _ => {}
}
function run(v: string) {
  match (v) {
    'go' => {
      start(v);
    }
    _ => {
      stop();
    }
  }
}
