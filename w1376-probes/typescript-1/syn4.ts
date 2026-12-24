export async function send(items: number[]) {
  for (let at = 0; at < items.length; at += 4)
    await Promise.all(items.slice(at, at + 4).map(([a, b]: any) => a >> (b)))
}
