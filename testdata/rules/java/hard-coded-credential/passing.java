import org.apache.http.auth.UsernamePasswordCredentials;

class Logins {
  Object client(String password) {
    return new UsernamePasswordCredentials("admin", password);
  }

  String url(String password) {
    return "jdbc:postgresql://db/app?user=app&password=" + password;
  }

  String template() {
    return "password=%s";
  }
}

final class QuotedLogin {
  // new UsernamePasswordCredentials("admin", "hunter2pass")
  private String comment = "see the password for details";
}
