using Amazon.CDK.AWS.IAM;

public class Roles
{
    public PolicyStatement Reports()
    {
        return new PolicyStatement(new PolicyStatementProps { Actions = new[] { "s3:GetObject" }, Resources = new[] { "arn:aws:s3:::reports/*" } });
    }

    public string Describe()
    {
        // Actions = new[] { "*" }
        return "Actions = new[] { \"*\" }";
    }
}
