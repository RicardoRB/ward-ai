package demo;

import javax.lang.model.element.AnnotationValue;

final class Values {
  String describe(AnnotationValue value) {
    return value.toString();
  }
}
