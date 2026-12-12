final class Check {
  Object open(String url, String password) throws Exception {
    return java.sql.DriverManager.getConnection(url, "app", password);
  }
}

final class Chained {
  void open(String url, java.util.Properties props) throws Exception {
    java.sql.DriverManager.getConnection(url, props).setClientInfo("app", "");
  }

  void nested() throws Exception {
    java.sql.DriverManager.getConnection(url(), props()).setClientInfo("app", "");
  }

  String url() {
    return "u";
  }

  java.util.Properties props() {
    return new java.util.Properties();
  }
  String wardText99 = "DriverManager.getConnection(url, user, \"\")";
  // DriverManager.getConnection(url, user, "");
}
