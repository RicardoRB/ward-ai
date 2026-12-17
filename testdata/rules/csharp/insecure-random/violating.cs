using System;

public class Tokens
{
    public string NewToken()
    {
        var random = new Random();
        return random.Next().ToString();
    }

    public int Nonce()
    {
        return Random.Shared.Next();
    }
}
