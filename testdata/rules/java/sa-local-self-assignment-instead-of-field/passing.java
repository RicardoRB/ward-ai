final class Box {
  private int size;

  Box(int size) {
    this.size = size;
  }
}

final class QuotedJavaSaLocalSelfAssignmentInsteadOfField {
  // size = size;
  private String quoted = "size = size;";
}
