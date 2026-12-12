import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object narrow() {
    return PolicyStatement.Builder.create().actions(List.of("s3:GetObject")).resources(List.of("*")).build();
  }

  Object scoped() {
    return PolicyStatement.Builder.create().actions(List.of("*")).resources(List.of("arn:aws:s3:::bucket/*")).build();
  }
}

final class QuotedPolicy {
  // PolicyStatement.Builder.create().actions(List.of("*")).resources(List.of("*")).build()
  private String quoted = "PolicyStatement.Builder.create().actions(List.of(\"*\")).resources(List.of(\"*\")).build()";
}
