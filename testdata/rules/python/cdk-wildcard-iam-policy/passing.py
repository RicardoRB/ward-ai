from aws_cdk import aws_iam as iam


def scoped(arn):
    first = iam.PolicyStatement(actions=["s3:GetObject"], resources=["*"])
    second = iam.PolicyStatement(actions=["*"], resources=[arn])
    third = iam.PolicyStatement(effect=iam.Effect.DENY, actions=["*"], resources=["*"])
    return first, second, third


# iam.PolicyStatement(actions=["*"], resources=["*"])
NOTE = 'iam.PolicyStatement(actions=["*"], resources=["*"])'
