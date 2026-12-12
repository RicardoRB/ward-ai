using System.Security.Cryptography;

public class Cipher
{
    public Aes Create()
    {
        var aes = Aes.Create();
        aes.Mode = CipherMode.CBC;
        return aes;
    }
}
