from aws_cdk import Stack, aws_s3 as s3


class Site(Stack):
    def __init__(self, scope, name):
        super().__init__(scope, name)
        first = s3.Bucket(self, "First", public_read_access=False)
        second = s3.Bucket(self, "Second", block_public_access=s3.BlockPublicAccess.BLOCK_ALL)
        third = s3.BlockPublicAccess(block_public_policy=True)
        return first, second, third


# s3.Bucket(self, "First", public_read_access=True)
NOTE = 's3.Bucket(self, "First", public_read_access=True)'
