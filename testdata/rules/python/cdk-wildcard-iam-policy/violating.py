from aws_cdk import aws_iam as iam


def admin():
    return iam.PolicyStatement(actions=["*"], resources=["*"])
