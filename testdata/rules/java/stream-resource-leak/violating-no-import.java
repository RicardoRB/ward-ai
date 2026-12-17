import java.nio.file.Path;

class T {
    long f(Path p) throws Exception {
        return Files.lines(p).count();
    }
}
