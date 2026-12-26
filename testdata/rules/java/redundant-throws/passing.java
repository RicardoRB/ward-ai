import java.io.FileNotFoundException;
import java.io.IOException;
import java.sql.SQLException;

class Reader {
  void a() throws IOException, SQLException {}

  void b() throws FileNotFoundException {}

  void c() throws IOException, InterruptedException {}
}

class Local {
  static class IOException extends Exception {}

  static class FileNotFoundException extends Exception {}

  void d() throws IOException, FileNotFoundException {}
}
