using System.Security.Cryptography;

public class Cipher
{
    public byte[] Seal(Aes aes, byte[] data)
    {
        return aes.EncryptEcb(data, PaddingMode.PKCS7);
    }

    public byte[] Open(Aes aes, byte[] data)
    {
        return aes.DecryptEcb(data, PaddingMode.PKCS7);
    }
}
