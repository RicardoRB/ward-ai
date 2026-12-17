using Microsoft.AspNetCore.Http;

public class Session
{
    public void Store(HttpResponse response, string token)
    {
        response.Cookies.Append("session", token, new CookieOptions { Secure = true, HttpOnly = true, SameSite = SameSiteMode.Strict });
    }

    public CookieOptions Build()
    {
        return new CookieOptions() { Secure = true, HttpOnly = true, SameSite = SameSiteMode.Strict, Path = "/" };
    }

    public string Describe()
    {
        // new CookieOptions { Path = "/" }
        return "new CookieOptions { Path = \"/\" }";
    }

    public CookieOptions Plain()
    {
        return new CookieOptions();
    }
}
