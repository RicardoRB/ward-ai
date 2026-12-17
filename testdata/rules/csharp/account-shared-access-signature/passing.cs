using System;
using Azure.Storage;
using Azure.Storage.Sas;

public class Signatures
{
    public string Blob(StorageSharedKeyCredential key)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1)) { BlobContainerName = "files", Identifier = "read-policy" };
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string Unknown()
    {
        return new Vendor.AccountSasBuilder().ToString();
    }

    public string Other()
    {
        return new AccountSasBuilderCache().ToString();
    }

    private class AccountSasBuilderCache
    {
    }
}
