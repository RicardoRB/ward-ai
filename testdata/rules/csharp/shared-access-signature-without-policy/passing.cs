using System;
using Azure.Storage;
using Azure.Storage.Blobs.Models;
using Azure.Storage.Sas;

public class Signatures
{
    public string WithPolicy(StorageSharedKeyCredential key)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1));
        builder.Identifier = "read-policy";
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string WithPolicyInInitializer(StorageSharedKeyCredential key)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1)) { Identifier = "read-policy" };
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string UserDelegation(UserDelegationKey delegation)
    {
        var builder = new BlobSasBuilder(BlobSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1));
        return builder.ToSasQueryParameters(delegation, "account").ToString();
    }

    public string BuilderFromElsewhere(BlobSasBuilder builder, StorageSharedKeyCredential key)
    {
        return builder.ToSasQueryParameters(key).ToString();
    }

    public string Unknown(StorageSharedKeyCredential key)
    {
        var builder = new Vendor.BlobSasBuilder();
        return builder.ToSasQueryParameters(key).ToString();
    }
}
