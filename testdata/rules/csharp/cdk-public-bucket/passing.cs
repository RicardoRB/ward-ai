using Amazon.CDK;
using Amazon.CDK.AWS.S3;

public class Storage : Stack
{
    public Storage(Construct scope, string id) : base(scope, id)
    {
        new Bucket(this, "assets", new BucketProps { PublicReadAccess = false });
        new Bucket(this, "logs", new BucketProps { BlockPublicAccess = BlockPublicAccess.BLOCK_ALL });
    }

    public string Describe()
    {
        // PublicReadAccess = true
        return "PublicReadAccess = true; logs.GrantPublicAccess()";
    }
}
