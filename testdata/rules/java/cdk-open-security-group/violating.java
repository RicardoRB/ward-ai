import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  void everything(SecurityGroup group) {
    group.addIngressRule(Peer.anyIpv4(), Port.allTraffic());
  }

  void shell(SecurityGroup group) {
    group.addIngressRule(Peer.anyIpv6(), Port.tcp(22));
  }

  void block(SecurityGroup group) {
    group.addIngressRule(Peer.ipv4("0.0.0.0/0"), Port.allTcp());
  }

  void service(Object service) {
    service.getConnections().allowFromAnyIpv4(Port.tcp(443));
  }
}
