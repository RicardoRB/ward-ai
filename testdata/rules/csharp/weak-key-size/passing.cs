using System.Security.Cryptography;

public class Keys
{
    public RSA Create()
    {
        var provider = new RSACryptoServiceProvider(2048);
        var other = RSA.Create(4096);
        return other;
    }

    public RSA Default()
    {
        return RSA.Create();
    }

    public string Describe()
    {
        // new RSACryptoServiceProvider(1024)
        return "RSA.Create(1024)";
    }
}
