class Stack {
  void everything(Object group) {
    group.addIngressRule(Peer.anyIpv4(), Port.allTraffic());
  }
}
