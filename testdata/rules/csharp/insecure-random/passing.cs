using System;
using System.Security.Cryptography;

public class Tokens
{
    public string NewToken()
    {
        return Convert.ToBase64String(RandomNumberGenerator.GetBytes(32));
    }

    public int Dice()
    {
        var random = new Random();
        return random.Next(1, 7);
    }

    public string Describe()
    {
        // new Random() for a token
        return "var token = new Random();";
    }
}
