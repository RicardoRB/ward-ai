import java.nio.file.FileSystem;
import java.nio.file.FileSystems;
import java.nio.file.Path;

class Archives {
    FileSystem open(Path path) throws Exception {
        return FileSystems.newFileSystem(path, (ClassLoader) null);
    }

    FileSystem other(Path path, ClassLoader loader) throws Exception {
        return FileSystems.newFileSystem(path, loader);
    }

    String text() {
        // FileSystems.newFileSystem(path, null)
        return "FileSystems.newFileSystem(path, null)";
    }
}
