class Queries {
  Object formatted(Object statement, String name) throws Exception {
    return statement.executeQuery(String.format("select * from users where name = '%s'", name));
  }
}
