using System.Security.Cryptography;

public class Cipher
{
    public byte[] Seal(Aes aes, byte[] data)
    {
        return aes.EncryptCbc(data, aes.IV, PaddingMode.PKCS7);
    }

    public string Describe()
    {
        // aes.EncryptEcb(data, PaddingMode.PKCS7)
        return "aes.EncryptEcb(data)";
    }
}
