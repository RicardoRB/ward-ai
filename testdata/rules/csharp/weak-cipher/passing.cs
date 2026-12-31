using System.Security.Cryptography;

public class Ciphers
{
    public Aes Strong()
    {
        var aes = Aes.Create();
        aes.Mode = CipherMode.CBC;
        return aes;
    }

    public AesGcm Authenticated(byte[] key)
    {
        return new AesGcm(key, 16);
    }
}

public class Checks
{
    public bool Reject(Aes aes)
    {
        switch (aes.Mode)
        {
            case CipherMode.ECB:
                return true;
        }
        var bad = aes.Mode switch { CipherMode.OFB => true, _ => false };
        return bad || aes.Mode == CipherMode.ECB || aes.Mode != (CipherMode.CFB) || aes.Mode is CipherMode.ECB or CipherMode.OFB;
    }
}
