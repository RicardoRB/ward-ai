using System;
using Azure.Storage;
using Azure.Storage.Sas;

public class Signatures
{
    public string Assigned(StorageSharedKeyCredential key)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1));
        builder.BlobContainerName = "files";
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string Initialized(StorageSharedKeyCredential key)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1)) { BlobContainerName = "files", BlobName = "a.txt" };
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string Chained(StorageSharedKeyCredential key)
    {
        return new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1)).ToSasQueryParameters(key).ToString();
    }
}
