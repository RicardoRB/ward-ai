import java.nio.file.Files;
import java.nio.file.Path;

class T {
    long f(Path p) throws Exception {
        try (Stream<String> lines = Files.lines(p)) {
            return lines.count();
        }
    }

    Stream<Path> g(Path p) throws Exception {
        return Files.list(p);
    }

    String h(Path p) throws Exception {
        // Files.lines(p)
        String s = "Files.lines(p)";
        return Files.readString(p);
    }
}

class Held {
    long f(Path p) throws Exception {
        Stream<String> lines = Files.lines(p);
        try (lines) {
            return lines.count();
        }
    }
}
