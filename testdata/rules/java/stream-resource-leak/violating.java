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
