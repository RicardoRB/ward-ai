using System;
using System.Security.Cryptography.X509Certificates;

public class Installer
{
    public void Own(X509Certificate2 certificate)
    {
        var storeName = StoreName.My;
        var store = new X509Store(storeName);
        store.Add(certificate);
    }

    public void Written(X509Certificate2 certificate)
    {
        var store = new X509Store(StoreName.Root);
        store.Add(certificate);
    }

    public void Unknown(X509Certificate2 certificate, StoreName name)
    {
        var store = new X509Store(name);
        store.Add(certificate);
    }

    public void NotAdded(StoreName unused)
    {
        var name = StoreName.Root;
        var store = new X509Store(name);
        store.Open(OpenFlags.ReadOnly);
        Console.WriteLine(store.Certificates.Count);
    }

    public void Other(Bag bag)
    {
        var name = StoreName.Root;
        bag.Add(name);
    }
}

public class Bag
{
    public void Add(StoreName name)
    {
    }
}
