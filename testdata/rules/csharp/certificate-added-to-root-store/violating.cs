using System.Security.Cryptography.X509Certificates;

public class Installer
{
    public void Install(X509Certificate2 certificate, X509Certificate2Collection more)
    {
        using var store = new X509Store(StoreName.Root, StoreLocation.CurrentUser);
        store.Open(OpenFlags.ReadWrite);
        store.Add(certificate);
        store.AddRange(more);
    }

    public void InstallScoped(X509Certificate2 certificate)
    {
        using (X509Store scoped = new X509Store("Root", StoreLocation.LocalMachine))
        {
            scoped.Add(certificate);
        }
    }

    public void InstallDirect(X509Certificate2 certificate)
    {
        new X509Store(StoreName.Root).Add(certificate);
    }
}
