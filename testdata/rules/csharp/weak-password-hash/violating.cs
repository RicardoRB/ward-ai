using System.Security.Cryptography;

public class Hasher
{
    public byte[] Derive(string password, byte[] salt)
    {
        var derive = new Rfc2898DeriveBytes(password, salt, 1000);
        return derive.GetBytes(32);
    }

    public byte[] Static(string password, byte[] salt)
    {
        return Rfc2898DeriveBytes.Pbkdf2(password, salt, 10_000, HashAlgorithmName.SHA256, 32);
    }
}
