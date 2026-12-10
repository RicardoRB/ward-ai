import java.sql.Connection;

class Sample {
  void query(javax.sql.DataSource source) throws Exception {
    Connection conn = source.getConnection();
    conn.commit();
  }

  boolean leaked(Connection conn) throws Exception {
    java.sql.Statement st = conn.createStatement();
    java.sql.ResultSet rs = st.executeQuery("select 1");
    return rs.next();
  }
}
