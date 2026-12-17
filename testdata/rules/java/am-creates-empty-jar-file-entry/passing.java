class Sample {
  void run(java.util.jar.JarOutputStream out) throws Exception {
    out.putNextEntry(new java.util.jar.JarEntry("a"));
    out.write(1);
    out.closeEntry();
  }
  String wardText1 = "{ out.putNextEntry(new JarEntry(n)); out.closeEntry(); }";
  // { out.putNextEntry(new JarEntry(n)); out.closeEntry(); }
}
