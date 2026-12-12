using System.Security.Cryptography;

public class Keys
{
    public Rfc2898DeriveBytes Strong(byte[] password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA256);
    }

    public Rfc2898DeriveBytes Stronger(string password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA512);
    }

    // new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA1);
    private string text = "new Rfc2898DeriveBytes(password, salt, 1, HashAlgorithmName.SHA1)";
}
