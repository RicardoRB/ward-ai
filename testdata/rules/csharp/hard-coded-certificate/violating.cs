using System;
using System.Security.Cryptography.X509Certificates;

public class Certs
{
    public void Run()
    {
        var a = new X509Certificate2(new byte[] { 1, 2, 3 });
        var b = new X509Certificate(Convert.FromBase64String("AAAAAaazaoensuth"));
    }
}
