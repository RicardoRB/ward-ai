import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  void web(SecurityGroup group) {
    group.addIngressRule(Peer.anyIpv4(), Port.tcp(443));
  }

  void inside(SecurityGroup group) {
    group.addIngressRule(Peer.ipv4("10.0.0.0/16"), Port.allTraffic());
  }
}

final class QuotedRule {
  // group.addIngressRule(Peer.anyIpv4(), Port.allTraffic());
  private String quoted = "group.addIngressRule(Peer.anyIpv4(), Port.allTraffic());";
}
