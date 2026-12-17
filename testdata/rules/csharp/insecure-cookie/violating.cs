using Microsoft.AspNetCore.Http;

public class Session
{
    public CookieOptions Build()
    {
        return new CookieOptions { Secure = false, HttpOnly = true };
    }

    public CookieOptions Relaxed()
    {
        var options = new CookieOptions() { HttpOnly = false };
        options.Secure = false;
        return options;
    }

    public void Configure(CookieBuilder cookie)
    {
        cookie.SecurePolicy = CookieSecurePolicy.None;
    }
}
