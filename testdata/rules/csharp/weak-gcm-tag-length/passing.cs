using System.Security.Cryptography;

public class Sealer
{
    public AesGcm Create(byte[] key)
    {
        return new AesGcm(key, 16);
    }

    public AesGcm Twelve(byte[] key)
    {
        return new AesGcm(key, 12);
    }

    public string Describe()
    {
        // new AesGcm(key, 8)
        return "new AesGcm(key, 8)";
    }
}
