export function app(call: (n: string) => void) {
  let lite: Promise<{ stop: () => void }> | undefined
  const begin = (reason?: string) => {
    if (lite) return lite
    call(reason ?? "")
    lite = Promise.resolve({ stop: () => undefined })
    return lite
  }
  return begin
}
