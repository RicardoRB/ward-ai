using System.Security.Cryptography;

public class Signer
{
    public object Make()
    {
        // DSA.Create();
        var text = "DSA.Create() and new DSACryptoServiceProvider()";
        var other = Other.Create();
        return ECDsa.Create();
    }

    public object Rsa()
    {
        return RSA.Create(2048);
    }
}
