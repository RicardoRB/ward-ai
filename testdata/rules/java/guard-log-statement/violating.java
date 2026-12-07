import org.slf4j.Logger;

final class Service {
  void run(Logger log, String name) {
    log.debug("name " + name);
  }

  void fail(Logger log, String request) {
    log.error("failed " + describe(request));
  }

  String describe(String request) {
    return request;
  }
}
