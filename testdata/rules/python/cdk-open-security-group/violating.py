from aws_cdk import Stack, aws_ec2 as ec2


class Net(Stack):
    def __init__(self, scope, name, group):
        super().__init__(scope, name)
        group.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(22))
