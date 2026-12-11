using Microsoft.AspNetCore.Http;

public class Session
{
    public CookieOptions Build()
    {
        return new CookieOptions { Domain = "www.example-shop.test" };
    }

    public string Describe()
    {
        // Domain = ".example-shop.test"
        return "options.Domain = \".example-shop.test\"";
    }
}
