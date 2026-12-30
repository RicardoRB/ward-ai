// let value = undefined; in a comment
const text = "return undefined;";
let value;
const constant = undefined;
function empty() {
  return;
}
function other() {
  return undefinedValue;
}

function pick(list) {
  if (list.length === 0) {
    return undefined;
  }
  return list[0];
}
function find(): string | undefined {
  return undefined;
}
const pick = (): number | null | undefined => {
  return undefined;
};
