import java.io.FileNotFoundException;
import java.io.IOException;

class Reader {
  void a() throws IOException, FileNotFoundException {}

  void b() throws IOException, IOException {}

  void c() throws Exception, IllegalStateException {}
}
