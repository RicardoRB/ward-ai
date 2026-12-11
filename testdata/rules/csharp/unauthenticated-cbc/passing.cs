using System.Security.Cryptography;

public class Cipher
{
    public Aes Create()
    {
        var aes = Aes.Create();
        aes.Mode = CipherMode.CBC;
        return aes;
    }

    public byte[] Tag(byte[] key, byte[] data)
    {
        return new HMACSHA256(key).ComputeHash(data);
    }

    public string Describe()
    {
        // aes.Mode = CipherMode.CBC;
        return "aes.Mode = CipherMode.CBC;";
    }
}
