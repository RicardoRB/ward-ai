class Sample {
  void run(java.io.InputStream in, byte[] buf) throws Exception {
    in.read(buf);
    in.read(buf, 0, buf.length);
  }
}
