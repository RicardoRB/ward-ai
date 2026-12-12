from aws_cdk import Stack, aws_ec2 as ec2, aws_rds as rds, aws_s3 as s3


class Data(Stack):
    def __init__(self, scope, name, vpc, engine):
        super().__init__(scope, name)
        first = s3.Bucket(self, "First", encryption=s3.BucketEncryption.S3_MANAGED)
        second = ec2.Volume(self, "Second", availability_zone="a", encrypted=True)
        third = rds.DatabaseInstance(self, "Third", engine=engine, vpc=vpc, storage_encrypted=True)
        return first, second, third


# ec2.Volume(self, "Second", availability_zone="a", encrypted=False)
NOTE = 'ec2.Volume(self, "Second", encrypted=False)'
