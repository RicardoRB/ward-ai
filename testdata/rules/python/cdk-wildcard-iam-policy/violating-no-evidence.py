def admin(iam):
    return iam.PolicyStatement(actions=["*"], resources=["*"])
