import java.io.ByteArrayInputStream;
import java.io.FileInputStream;

class Sample {
  void closed(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    try {
      in.read();
    } finally {
      in.close();
    }
  }

  FileInputStream handed(java.io.File file) throws Exception {
    FileInputStream in = new FileInputStream(file);
    return in;
  }

  void memory(byte[] data) throws Exception {
    ByteArrayInputStream in = new ByteArrayInputStream(data);
    in.read();
  }

  String wrapsResource(String host) throws Exception {
    try (java.net.Socket socket = new java.net.Socket(host, 80)) {
      java.io.BufferedReader reader =
          new java.io.BufferedReader(new java.io.InputStreamReader(socket.getInputStream()));
      return reader.readLine();
    }
  }
}
