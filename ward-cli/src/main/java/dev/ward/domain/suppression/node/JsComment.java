package dev.ward.domain.suppression.node;

/**
 * One comment of a JavaScript or TypeScript source.
 *
 * @param body the text between the comment markers
 * @param startLine the 1-based line where the comment starts
 * @param endLine the line where it ends
 */
record JsComment(String body, int startLine, int endLine) {
  /** Returns whether the comment is on one line. */
  boolean singleLine() {
    return startLine == endLine;
  }
}
