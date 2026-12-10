import org.slf4j.Logger;

final class Service {
  void run(Logger log, String name) {
    if (log.isDebugEnabled()) {
      log.debug("name " + name);
    }
  }

  void fail(Logger log, String id) {
    log.error("failed {}", id);
  }

  void lazy(Logger log, String id) {
    log.info(() -> "lazy " + id);
  }
}
