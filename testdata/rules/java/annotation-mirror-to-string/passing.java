package demo;

import javax.lang.model.element.AnnotationMirror;

final class Mirrors {
  // mirror.toString() has no specified format
  static final String TEXT = "mirror.toString()";

  String describe(AnnotationMirror mirror) {
    return mirror.getAnnotationType().asElement().getSimpleName().toString();
  }

  String other(Object value) {
    return value.toString();
  }
}
