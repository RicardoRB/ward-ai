import java.sql.Connection;

class Sample {
  void closed(javax.sql.DataSource source) throws Exception {
    Connection conn = source.getConnection();
    conn.commit();
    conn.close();
  }

  Connection handed(javax.sql.DataSource source) throws Exception {
    Connection conn = source.getConnection();
    return conn;
  }

  boolean locked(Connection conn) throws Exception {
    try (java.sql.PreparedStatement st = conn.prepareStatement("select 1")) {
      java.sql.ResultSet rs = st.executeQuery();
      return rs.next();
    }
  }
}
