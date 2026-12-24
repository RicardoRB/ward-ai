export function count(unique: string[], call: (n: number) => void) {
  for (let start = 0; start < unique.length; start += 16) call(start)
}
