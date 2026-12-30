using System.Security.Cryptography;

public class Ciphers
{
    public SymmetricAlgorithm Old()
    {
        return DES.Create();
    }

    public SymmetricAlgorithm Triple()
    {
        return new TripleDESCryptoServiceProvider();
    }

    public void Pattern(Aes aes)
    {
        aes.Mode = CipherMode.ECB;
    }

    public void Feedback(Aes aes)
    {
        aes.Mode = CipherMode.OFB;
        aes.Mode = CipherMode.CFB;
    }
}

public class Passes
{
    public void Use(Aes aes, bool legacy)
    {
        var mode = CipherMode.ECB; // stays
        Set(aes, CipherMode.OFB); // stays
        aes.Mode = legacy == true ? CipherMode.CFB : CipherMode.CBC; // stays
    }

    private void Set(Aes aes, CipherMode mode) => aes.Mode = mode;
}
