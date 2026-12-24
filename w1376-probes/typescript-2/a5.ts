export async function send(unique: [string, Uint8Array][], call: any) {
  for (let start = 0; start < unique.length; start += 16)
    await Promise.all(
      unique.slice(start, start + 16).map(([sha, bytes]) => call(sha, bytes)),
    )
  return 1
}
