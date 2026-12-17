import java.sql.Connection;
import java.sql.Statement;

class Queries {
  Object formatted(Statement statement, String name) throws Exception {
    return statement.executeQuery(String.format("select * from users where name = '%s'", name));
  }

  Object prepared(Connection connection, String name) throws Exception {
    return connection.prepareStatement("select * from users where name = '%s'".formatted(name));
  }
}
