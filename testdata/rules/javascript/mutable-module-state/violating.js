let active = 0;

export function start() {
  active += 1;
}

let cache;

export const reset = () => {
  cache = undefined;
};

export const read = () => active + (cache ?? '').length;
