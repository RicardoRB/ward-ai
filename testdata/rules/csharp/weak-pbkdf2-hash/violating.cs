using System.Security.Cryptography;

public class Keys
{
    public Rfc2898DeriveBytes Explicit(byte[] password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA1);
    }

    public Rfc2898DeriveBytes Md5(byte[] password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.MD5);
    }

    public Rfc2898DeriveBytes Default(string password, byte[] salt)
    {
        return new Rfc2898DeriveBytes(password, salt, 600000);
    }
}
