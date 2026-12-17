using System.Security.Cryptography;

public class Sealer
{
    public void Seal(AesGcm gcm, byte[] data, byte[] cipher, byte[] tag)
    {
        gcm.Encrypt(new byte[12], data, cipher, tag);
    }

    public void Open(AesGcm gcm, byte[] data, byte[] cipher, byte[] tag)
    {
        gcm.Decrypt(new byte[] { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12 }, cipher, tag, data, null);
    }
}
