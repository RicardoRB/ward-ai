import java.sql.Connection;
import java.sql.Statement;

class Queries {
  private static final String TABLE = "users";

  Object constant(Statement statement) throws Exception {
    return statement.executeQuery("select * from " + TABLE);
  }

  Object literals(Statement statement) throws Exception {
    return statement.executeQuery("select * from " + "users");
  }

  Object parameters(Connection connection) throws Exception {
    return connection.prepareStatement("select * from users where name = ?");
  }
}

final class QuotedJoin {
  // statement.executeQuery("select " + name);
  private String quoted = "statement.executeQuery(\"select \" + name);";
}
