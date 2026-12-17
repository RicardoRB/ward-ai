using Microsoft.AspNetCore.Http;

public class Session
{
    public CookieOptions Build()
    {
        return new CookieOptions { Secure = true, HttpOnly = true };
    }

    public void Configure(CookieBuilder cookie)
    {
        cookie.SecurePolicy = CookieSecurePolicy.Always;
        cookie.HttpOnly = true;
    }

    public string Describe()
    {
        // options.Secure = false;
        return "options.Secure = false; cookie.SecurePolicy = CookieSecurePolicy.None;";
    }
}
