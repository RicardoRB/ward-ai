using Microsoft.WindowsAzure.Storage.Blob;

public class Sas
{
    public string Make(CloudBlob blob, SharedAccessBlobPolicy policy)
    {
        return blob.GetSharedAccessSignature(policy, null, null, SharedAccessProtocol.HttpsOrHttp, null);
    }
}
