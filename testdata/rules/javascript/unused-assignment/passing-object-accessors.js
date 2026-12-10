let label = "";
export const field = {
  get label() {
    return label;
  },
  set label(next) {
    label = next;
  },
};

let count = 0;
export const counter = {
  read() {
    return count;
  },
  bump(step) {
    count = count + step;
  },
};

let last = null;
export const recorder = {
  set value(next) {
    last = next;
  },
  *history() {
    yield last;
  },
};
