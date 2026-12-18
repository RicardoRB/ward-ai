class WidgetBuilder {
  private String name;

  WidgetBuilder name(String name) {
    this.name = name;
    return this;
  }

  static WidgetBuilder create(String name) {
    return new WidgetBuilder();
  }

  @Override
  WidgetBuilder newInstance(String name) {
    return new WidgetBuilder();
  }

  WidgetBuilder copy() {
    return new WidgetBuilder();
  }

  Widget build() {
    return new Widget(name);
  }
}

class Widget {
  Widget name(String name) {
    return new Widget();
  }
}

class Other {
  static class Builder {
    Other get(String name) {
      return new Other();
    }
  }
}
