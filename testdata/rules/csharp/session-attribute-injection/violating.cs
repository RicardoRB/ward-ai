using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Keep()
    {
        var role = Request.Query["role"];
        HttpContext.Session.SetString("role", role);
    }

    public void Name()
    {
        var key = Request.Query["key"];
        HttpContext.Session.SetString(key, "1");
    }

    public void Relay()
    {
        var role = Request.Query["role"];
        Save(role);
    }

    private void Save(string value)
    {
        HttpContext.Session.SetString("saved", value);
    }
}
