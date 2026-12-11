// function first(x: number) {} in a comment
const text = "function first(x: number) {}";
function first(x: number): number {
  return x;
}
class Box {
  open(x: number): number {
    return x;
  }
  field = 1;
}
const arrow = (x: number) => x;
const table = {
  load: async function loadNow(key: string) {
    return key;
  },
  save: function saveNow(key: string) {
    return key;
  },
};
