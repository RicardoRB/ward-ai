using System.Security.Cryptography;

public class Hashes
{
    public byte[] Of(byte[] data)
    {
        var a = SHA256.Create().ComputeHash(data);
        return MD5.Create().ComputeHash(a);
    }
}
