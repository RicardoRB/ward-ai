import org.apache.http.auth.UsernamePasswordCredentials;

class Logins {
  Object client() {
    return new UsernamePasswordCredentials("admin", "hunter2pass");
  }

  Object header() {
    return Credentials.basic("admin", "hunter2pass");
  }

  String url() {
    return "jdbc:postgresql://db/app?user=app&password=s3cretvalue";
  }
}
