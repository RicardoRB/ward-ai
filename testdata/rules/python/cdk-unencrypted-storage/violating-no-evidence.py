def build(ec2, scope):
    return ec2.Volume(scope, "Second", availability_zone="a", encrypted=False)
