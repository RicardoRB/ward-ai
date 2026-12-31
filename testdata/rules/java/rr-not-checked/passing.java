
class Sample {
  void run(java.io.InputStream in, byte[] buf) throws Exception {
    int r = in.read(buf);
    in.read();
  }

  void skipHeader(java.io.InputStream in) throws Exception {
    for (int i = 0; i < 4; i++) {
      in.read();
    }
  }
}
