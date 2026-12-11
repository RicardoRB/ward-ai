using System.Security.Cryptography;

public class Cipher
{
    public void Prepare(Aes aes)
    {
        aes.GenerateIV();
        aes.IV = RandomNumberGenerator.GetBytes(16);
    }

    public ICryptoTransform Start(Aes aes, byte[] key, byte[] iv)
    {
        return aes.CreateEncryptor(key, iv);
    }

    public string Describe()
    {
        // aes.IV = new byte[16];
        return "aes.IV = new byte[16];";
    }
}
