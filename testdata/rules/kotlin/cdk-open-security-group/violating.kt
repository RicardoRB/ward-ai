package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f(group: SecurityGroup) {
    group.addIngressRule(Peer.anyIpv4(), Port.allTraffic())
    group.addIngressRule(Peer.anyIpv6(), Port.tcp(22))
    group.addIngressRule(Peer.ipv4("0.0.0.0/0"), Port.allTcp())
    service.connections.allowFromAnyIpv4(Port.tcp(443))
}
