class Queries {
  Object joined(Object statement, String name) throws Exception {
    return statement.executeQuery("select * from users where name = '" + name + "'");
  }
}
