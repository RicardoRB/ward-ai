using System.Security.Cryptography;

public class Sealer
{
    public AesGcm Create(byte[] key)
    {
        return new AesGcm(key, 8);
    }

    public AesCcm Other(byte[] key)
    {
        return new AesCcm(key, 4);
    }
}
