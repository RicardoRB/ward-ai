package demo;

import javax.lang.model.element.AnnotationValue;

final class Values {
  // value.toString() has no specified format
  static final String TEXT = "value.toString()";

  Object read(AnnotationValue value) {
    return value.getValue();
  }

  String other(Object value) {
    return value.toString();
  }
}
