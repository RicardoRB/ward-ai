func wait(_ ready: () async -> Bool) async {
  while await !ready() {
    await Task.yield()
  }
}
