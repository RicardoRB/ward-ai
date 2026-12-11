package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f(group: SecurityGroup) {
    group.addIngressRule(Peer.anyIpv4(), Port.tcp(443))
    group.addIngressRule(Peer.ipv4("10.0.0.0/16"), Port.allTraffic())
    group.addIngressRule(Peer.securityGroupId("sg-1"), Port.tcp(22))
    // group.addIngressRule(Peer.anyIpv4(), Port.allTraffic())
    val text = "group.addIngressRule(Peer.anyIpv4(), Port.allTraffic())"
}
