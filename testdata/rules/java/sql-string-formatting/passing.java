import java.sql.Connection;
import java.sql.Statement;

class Queries {
  Object fixed(Statement statement) throws Exception {
    return statement.executeQuery("select * from users");
  }

  Object parameters(Connection connection, String name) throws Exception {
    var prepared = connection.prepareStatement("select * from users where name = ?");
    prepared.setString(1, name);
    return prepared;
  }

  String message(String name) {
    return String.format("hello %s", name);
  }
}

final class QuotedSql {
  // statement.executeQuery(String.format("select %s", name));
  private String quoted = "statement.executeQuery(String.format(\"select %s\", name));";
}
