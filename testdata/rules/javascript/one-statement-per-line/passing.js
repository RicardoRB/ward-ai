export function pair(a) {
  for (let i = 0; i < a; i++) {
    a += i;
  }
  const b = a + 1;
  return b;
}
// A comment; it may hold a semicolon.
export const text = 'a; b';
export function guard(list, target) {
  const key = 'a'
  ;(target)[key] = list.length
  ;[list.length, 2].forEach(() => undefined)
}

const first = 1
;['a', 'b'].forEach((item) => item)
const second = 2
;(() => second)()
