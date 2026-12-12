package demo;

import javax.lang.model.element.AnnotationMirror;

final class Mirrors {
  String describe(AnnotationMirror mirror) {
    return mirror.toString();
  }
}
