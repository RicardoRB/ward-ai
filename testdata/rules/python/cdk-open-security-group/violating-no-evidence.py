def open_up(group, ec2):
    group.add_ingress_rule(ec2.Peer.any_ipv4(), ec2.Port.tcp(22))
