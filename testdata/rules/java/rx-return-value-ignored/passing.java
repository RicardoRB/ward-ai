final class Streams {
  void run(Feed feed) {
    Object kept = feed.load();
    feed.touch();
    feed.subscribeAll();
  }
}
