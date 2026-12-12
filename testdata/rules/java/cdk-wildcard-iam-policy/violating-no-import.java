class Stack {
  Object everything() {
    return PolicyStatement.Builder.create().actions(List.of("*")).resources(List.of("*")).build();
  }
}
