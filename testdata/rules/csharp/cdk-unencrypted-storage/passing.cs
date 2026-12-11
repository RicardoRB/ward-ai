using Amazon.CDK;
using Amazon.CDK.AWS.RDS;
using Amazon.CDK.AWS.S3;

public class Storage : Stack
{
    public Storage(Construct scope, string id) : base(scope, id)
    {
        new Bucket(this, "assets", new BucketProps { Encryption = BucketEncryption.S3_MANAGED });
        new DatabaseInstanceProps { StorageEncrypted = true };
    }

    public string Describe()
    {
        // StorageEncrypted = false
        return "StorageEncrypted = false BucketEncryption.UNENCRYPTED";
    }
}
