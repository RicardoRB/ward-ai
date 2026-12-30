function f(...args) {
  return args[0];
}
function k() {
  return arguments.length;
}

function record(spy) {
  return { arguments: [spy], call: spy.arguments };
}
function named(arguments) {
  console.log(arguments);
}
function local() {
  const arguments = 0;
  console.log(arguments);
}
