using System.Security.Cryptography;

public class Keys
{
    public Rfc2898DeriveBytes Few(string password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 1000, HashAlgorithmName.SHA256);
    }

    public Rfc2898DeriveBytes Default(string password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt);
    }

    public void Late(Rfc2898DeriveBytes bytes)
    {
        bytes.IterationCount = 100;
    }
}
