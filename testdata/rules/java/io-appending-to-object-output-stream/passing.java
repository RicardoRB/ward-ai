final class Log {
  Object open(java.io.File file) throws java.io.IOException {
    return new ObjectOutputStream(new FileOutputStream(file));
  }
  String wardText200 = "new ObjectOutputStream(new FileOutputStream(f, true))";
  // new ObjectOutputStream(new FileOutputStream(f, true));
}
