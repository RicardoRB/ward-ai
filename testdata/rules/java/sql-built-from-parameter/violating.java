import java.sql.Connection;
import java.sql.Statement;

class Queries {
  Object joined(Statement statement, String name) throws Exception {
    return statement.executeQuery("select * from users where name = '" + name + "'");
  }

  Object leading(Connection connection, String table) throws Exception {
    return connection.prepareStatement(table + " where id = 1");
  }
}
