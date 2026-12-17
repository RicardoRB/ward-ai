using System.Security.Cryptography;

public class Keys
{
    public Rfc2898DeriveBytes Many(string password, byte[] salt, int count)
    {
        var a = new Rfc2898DeriveBytes(password, salt, 600000, HashAlgorithmName.SHA256);
        var b = new Rfc2898DeriveBytes(password, salt, count, HashAlgorithmName.SHA256);
        return a;
    }

    public void Late(Rfc2898DeriveBytes bytes)
    {
        bytes.IterationCount = 100000;
    }

    // new Rfc2898DeriveBytes(password, salt, 1000);
    private string text = "new Rfc2898DeriveBytes(password, salt, 1000)";
}
