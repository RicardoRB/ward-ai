using System.Security.Cryptography.X509Certificates;

public class Installer
{
    public void Own(X509Certificate2 certificate)
    {
        using var store = new X509Store(StoreName.My, StoreLocation.CurrentUser);
        store.Open(OpenFlags.ReadWrite);
        store.Add(certificate);
    }

    public void Read()
    {
        using var store = new X509Store(StoreName.Root, StoreLocation.CurrentUser);
        store.Open(OpenFlags.ReadOnly);
        var count = store.Certificates.Count;
        store.Close();
    }

    public void Elsewhere(X509Certificate2 certificate)
    {
        var store = new X509Store(StoreName.Root);
        store = new X509Store(StoreName.CertificateAuthority);
        var list = new System.Collections.Generic.List<string>();
        list.Add("Root");
    }

    public void Another(Bag store, X509Certificate2 certificate)
    {
        store.Add(certificate);
    }

    public void Unknown(Mystery store)
    {
        store.Add(null);
    }
}

public class Bag
{
    public void Add(X509Certificate2 certificate) { }
}
