using System;
using System.Security.Cryptography;

public class Keys
{
    public byte[] Enough(string password, byte[] salt, int size)
    {
        var iterations = 600000;
        var derive = new Rfc2898DeriveBytes(password, salt, iterations);
        return derive.GetBytes(size);
    }

    public byte[] Raised(string password, byte[] salt, int size)
    {
        var iterations = 1000;
        iterations = 210000;
        var derive = new Rfc2898DeriveBytes(password, salt, iterations);
        return derive.GetBytes(size);
    }

    public byte[] Property(string password, byte[] salt, int size)
    {
        var count = 1000;
        var derive = new Rfc2898DeriveBytes(password, salt, count);
        derive.IterationCount = 100000;
        return derive.GetBytes(size);
    }

    public byte[] Given(string password, byte[] salt, int count, int size)
    {
        var derive = new Rfc2898DeriveBytes(password, salt, count);
        return derive.GetBytes(size);
    }

    public int Other()
    {
        var iterations = 1000;
        var list = new System.Collections.Generic.List<int>(iterations);
        return list.Count;
    }
}
