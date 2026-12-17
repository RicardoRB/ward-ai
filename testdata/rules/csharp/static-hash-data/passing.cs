using System.Security.Cryptography;

public class Hashes
{
    public byte[] Of(byte[] data)
    {
        var a = SHA256.HashData(data);
        using var sha = SHA256.Create();
        return sha.ComputeHash(a);
    }

    // SHA256.Create().ComputeHash(data);
    private string text = "SHA256.Create().ComputeHash(data);";
}
