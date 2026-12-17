from aws_cdk import Stack, aws_s3 as s3


class Site(Stack):
    def __init__(self, scope, name):
        super().__init__(scope, name)
        first = s3.Bucket(self, "First", public_read_access=True)
        second = s3.Bucket(self, "Second", access_control=s3.BucketAccessControl.PUBLIC_READ)
        third = s3.BlockPublicAccess(block_public_policy=False)
        first.grant_public_access()
        return second, third
