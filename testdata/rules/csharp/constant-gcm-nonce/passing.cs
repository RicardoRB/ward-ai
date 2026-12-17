using System.Security.Cryptography;

public class Sealer
{
    public void Seal(AesGcm gcm, byte[] data, byte[] cipher, byte[] tag)
    {
        var nonce = RandomNumberGenerator.GetBytes(12);
        gcm.Encrypt(nonce, data, cipher, tag);
    }

    public string Describe()
    {
        // gcm.Encrypt(new byte[12], data, cipher, tag)
        return "gcm.Encrypt(new byte[12], data, cipher, tag)";
    }
}
