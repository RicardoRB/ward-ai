using Microsoft.WindowsAzure.Storage.Blob;

public class Sas
{
    public string Make(CloudBlob blob, SharedAccessBlobPolicy policy)
    {
        var a = blob.GetSharedAccessSignature(policy, null, null, SharedAccessProtocol.HttpsOnly, null);
        return a + blob.GetSharedAccessSignature(policy);
    }

    // blob.GetSharedAccessSignature(policy, null, null, SharedAccessProtocol.HttpsOrHttp, null);
    private string text = "blob.GetSharedAccessSignature(policy, null, null, SharedAccessProtocol.HttpsOrHttp, null);";
}
