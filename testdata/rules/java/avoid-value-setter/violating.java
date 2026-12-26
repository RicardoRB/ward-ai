class Setter {
  void fill(Request.Builder builder, Color color) {
    builder.setColorValue(Color.RED.getNumber());
    setModeValue(Mode.FAST.getNumber());
  }
}
