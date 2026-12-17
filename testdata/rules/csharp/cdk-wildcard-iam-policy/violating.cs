using Amazon.CDK.AWS.IAM;

public class Roles
{
    public PolicyStatement Everything()
    {
        return new PolicyStatement(new PolicyStatementProps { Actions = new[] { "*" }, Resources = new[] { "arn:aws:s3:::reports" } });
    }

    public PolicyStatement Anywhere()
    {
        return new PolicyStatement(new PolicyStatementProps { Actions = new[] { "s3:GetObject" }, Resources = new[] { "*" } });
    }
}
