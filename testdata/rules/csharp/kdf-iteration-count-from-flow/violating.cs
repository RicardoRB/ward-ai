using System;
using System.Security.Cryptography;

public class Keys
{
    public byte[] Fixed(string password, byte[] salt, int size)
    {
        var iterations = 1000;
        var derive = new Rfc2898DeriveBytes(password, salt, iterations);
        return derive.GetBytes(size);
    }

    public byte[] Sometimes(string password, byte[] salt, int size)
    {
        var iterations = 100;
        Random random = new Random();
        if (random.Next(6) == 4)
        {
            iterations = 100000;
        }

        var derive = new Rfc2898DeriveBytes(password, salt, iterations);
        return derive.GetBytes(size);
    }
}
