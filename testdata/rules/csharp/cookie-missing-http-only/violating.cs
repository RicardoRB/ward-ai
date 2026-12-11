using Microsoft.AspNetCore.Http;

public class Session
{
    public void Store(HttpResponse response, string token)
    {
        response.Cookies.Append("session", token, new CookieOptions { Path = "/" });
    }

    public CookieOptions Build()
    {
        return new CookieOptions() { Path = "/", MaxAge = System.TimeSpan.FromHours(1) };
    }
}
