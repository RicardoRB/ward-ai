function f(...args) {
  return args[0];
}
function k() {
  return arguments.length;
}

function record(spy) {
  return { arguments: [spy], call: spy.arguments };
}
