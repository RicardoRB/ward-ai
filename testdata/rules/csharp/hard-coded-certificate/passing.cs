using System;
using System.Security.Cryptography.X509Certificates;

public class Certs
{
    public void Run(byte[] data, string path)
    {
        var a = new X509Certificate2(data);
        var b = new X509Certificate2(path);
        var c = new X509Certificate2("Certificate.cer");
    }

    // new X509Certificate2(new byte[] { 1, 2, 3 });
    private string text = "new X509Certificate2(new byte[] { 1, 2, 3 })";
}
