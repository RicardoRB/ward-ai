import java.nio.file.Files;
import java.nio.file.Path;

class T {
    long f(Path p) throws Exception {
        return Files.lines(p).count();
    }

    void g(Path p) throws Exception {
        Files.walk(p).forEach(x -> use(x));
        Stream<Path> s = Files.list(p);
    }
}

class ClosedElsewhere {
  void sibling(Path p, boolean flag) throws Exception {
    if (flag) {
      Stream<String> lines = Files.lines(p); // BAD
      lines.count();
    } else {
      Stream<String> lines = Files.lines(p);
      try (lines) {
        lines.count();
      }
    }
  }

  void early(Path p, boolean flag) throws Exception {
    Stream<String> rows = Files.lines(p); // BAD
    if (flag) {
      return;
    }
    try (rows) {
      rows.count();
    }
  }
}
