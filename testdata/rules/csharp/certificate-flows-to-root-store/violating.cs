using System;
using System.Security.Cryptography.X509Certificates;

public class Installer
{
    public void Maybe(X509Certificate2 certificate, bool shared)
    {
        var storeName = StoreName.Root;
        if (shared)
        {
            storeName = StoreName.My;
        }

        var store = new X509Store(storeName);
        store.Open(OpenFlags.ReadWrite);
        store.Add(certificate);
    }

    public void Later(X509Certificate2 certificate)
    {
        StoreName name = StoreName.My;
        name = StoreName.Root;
        X509Store store = new X509Store(name, StoreLocation.CurrentUser);
        store.AddRange(new X509Certificate2Collection(certificate));
    }

    public void Direct(X509Certificate2 certificate)
    {
        var name = StoreName.Root;
        new X509Store(name).Add(certificate);
    }
}
