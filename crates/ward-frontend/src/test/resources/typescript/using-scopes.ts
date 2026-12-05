export async function handle(open: () => Disposable, openLater: () => AsyncDisposable) {
  using first = open(), second = open();
  await using later = openLater();
  for (let i = 0; i < 2; i++) {
    using inner = open();
    inner.touch(i);
  }
  first.touch(second, later);
}
