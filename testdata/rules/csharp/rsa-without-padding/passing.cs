using System.Security.Cryptography;

public class Vault
{
    public byte[] Seal(RSA key, byte[] data)
    {
        return key.Encrypt(data, RSAEncryptionPadding.OaepSHA256);
    }

    public byte[] Sign(RSA key, byte[] data)
    {
        return key.SignData(data, HashAlgorithmName.SHA256, RSASignaturePadding.Pkcs1);
    }

    public string Describe()
    {
        // RSAEncryptionPadding.Pkcs1
        return "RSAEncryptionPadding.Pkcs1";
    }
}
