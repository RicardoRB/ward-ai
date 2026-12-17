using System;
using Azure.Storage;
using Azure.Storage.Sas;

public class Signatures
{
    public string Account(StorageSharedKeyCredential key)
    {
        var builder = new AccountSasBuilder(AccountSasPermissions.Read, DateTimeOffset.UtcNow.AddHours(1), AccountSasServices.Blobs, AccountSasResourceTypes.Object);
        return builder.ToSasQueryParameters(key).ToString();
    }

    public AccountSasBuilder Other()
    {
        return new AccountSasBuilder(AccountSasPermissions.All, DateTimeOffset.UtcNow.AddDays(1), AccountSasServices.All, AccountSasResourceTypes.All);
    }
}
