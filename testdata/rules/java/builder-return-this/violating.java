class WidgetBuilder {
  private String name;

  WidgetBuilder name(String name) {
    return new WidgetBuilder();
  }

  public final WidgetBuilder size(int size) {
    return new WidgetBuilder();
  }
}
