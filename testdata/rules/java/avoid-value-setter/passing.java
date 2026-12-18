class Setter {
  void fill(Request.Builder builder, Color color) {
    builder.setColor(Color.RED);
    builder.setColorValue(3);
    builder.setColorValue(color.ordinal());
    builder.setCount(Color.RED.getNumber());
    builder.setName(Color.RED.getName());
  }
}
