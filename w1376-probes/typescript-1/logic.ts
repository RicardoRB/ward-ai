export class Loud<T> extends Set<T> {
  constructor(items: Iterable<T>) {
    super()
    for (const item of items) super.add(item)
  }
}
export function outer() {
  return inner()

  function inner() {
    return 1
  }
}
let job: Promise<number> | undefined
export const start = () => {
  if (job) return job
  job = Promise.resolve(1)
  return job
}
const Box = { map: (f: (n: number) => unknown) => f }
export const picked = Box.map((n) => {
  if (n > 1) return
  return n
})
export function* wait(ready: Generator<unknown, boolean>) {
  while (!(yield* ready)) yield 1
}
export function first(text: string) {
  for (const ch of text) {
    return ch
  }
  return ""
}
