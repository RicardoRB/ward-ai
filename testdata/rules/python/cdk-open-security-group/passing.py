from aws_cdk import Stack, aws_ec2 as ec2


class Net(Stack):
    def __init__(self, scope, name, group, other):
        super().__init__(scope, name)
        group.add_ingress_rule(ec2.Peer.ipv4("10.0.0.0/16"), ec2.Port.tcp(22))
        group.add_egress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(443))
        group.add_ingress_rule(other, ec2.Port.tcp(22))


# group.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(22))
NOTE = "group.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(22))"
