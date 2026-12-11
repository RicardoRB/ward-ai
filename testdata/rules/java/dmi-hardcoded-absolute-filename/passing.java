final class Check {
  Object open(String directory) {
    return new java.io.File(directory, "app.conf");
  }
  String wardText100 = "new File(\"/etc/app.conf\")";
  // new File("/etc/app.conf");
}
