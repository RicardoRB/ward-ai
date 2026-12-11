using Microsoft.AspNetCore.Http;

public class Session
{
    public CookieOptions Build()
    {
        return new CookieOptions { Domain = ".example-shop.test" };
    }

    public CookieOptions Other()
    {
        var options = new CookieOptions();
        options.Domain = ".example-shop.test";
        return options;
    }
}
