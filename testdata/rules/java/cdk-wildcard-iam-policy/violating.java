import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object everything() {
    return PolicyStatement.Builder.create().actions(List.of("*")).resources(List.of("*")).build();
  }

  Object listed() {
    return PolicyStatement.Builder.create().effect(Effect.ALLOW).actions(Arrays.asList("*")).resources(Arrays.asList("*")).build();
  }
}
