export function check(header: string | null): void {
  if (!header) {
    assert.fail("invalid header");
  }
}
