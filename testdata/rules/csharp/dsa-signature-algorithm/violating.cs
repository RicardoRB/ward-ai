using System.Security.Cryptography;

public class Signer
{
    public DSA Make()
    {
        return DSA.Create();
    }

    public object Legacy()
    {
        return new DSACryptoServiceProvider();
    }
}
