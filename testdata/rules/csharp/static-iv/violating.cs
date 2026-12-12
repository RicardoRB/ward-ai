using System.Security.Cryptography;

public class Cipher
{
    public void Prepare(Aes aes)
    {
        aes.IV = new byte[16];
        aes.IV = new byte[] { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 };
    }

    public ICryptoTransform Start(Aes aes, byte[] key)
    {
        return aes.CreateEncryptor(key, new byte[16]);
    }
}
