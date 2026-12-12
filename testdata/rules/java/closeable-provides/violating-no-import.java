final class FileModule {
  @Provides
  FileOutputStream stream() throws IOException {
    return new FileOutputStream("/tmp/out");
  }
}
