final class Check {
  Object open() throws Exception {
    return java.sql.DriverManager.getConnection(url(), "app", "secret").prepareStatement("select 1");
  }

  String url() {
    return "u";
  }
}
