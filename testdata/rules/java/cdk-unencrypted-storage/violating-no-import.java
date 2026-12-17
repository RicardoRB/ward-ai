class Stack {
  Object volume() {
    return Volume.Builder.create(this, "disk").encrypted(false).build();
  }
}
