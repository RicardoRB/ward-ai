
class Archives {
    FileSystem open(Path path) throws Exception {
        return FileSystems.newFileSystem(path, null);
    }
}
