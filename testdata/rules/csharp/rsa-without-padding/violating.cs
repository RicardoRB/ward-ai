using System.Security.Cryptography;

public class Vault
{
    public byte[] Seal(RSA key, byte[] data)
    {
        return key.Encrypt(data, RSAEncryptionPadding.Pkcs1);
    }

    public byte[] Open(RSA key, byte[] data)
    {
        return key.Decrypt(data, System.Security.Cryptography.RSAEncryptionPadding.Pkcs1);
    }
}
