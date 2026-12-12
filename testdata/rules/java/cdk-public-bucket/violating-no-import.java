class Stack {
  Object open() {
    return Bucket.Builder.create(this, "open").publicReadAccess(true).build();
  }
}
