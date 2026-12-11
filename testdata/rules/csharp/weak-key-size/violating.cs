using System.Security.Cryptography;

public class Keys
{
    public RSA Create()
    {
        var provider = new RSACryptoServiceProvider(1024);
        var other = RSA.Create(512);
        return other;
    }

    public DSA Sign()
    {
        return new DSACryptoServiceProvider(1024);
    }
}
