using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Keep()
    {
        HttpContext.Session.SetString("role", "visitor");
    }

    public void Page()
    {
        var page = int.Parse(Request.Query["page"]);
        HttpContext.Session.SetInt32("page", page);
    }

    public string Show()
    {
        var role = Request.Query["role"];
        // HttpContext.Session.SetString("role", role);
        return "Session.SetString(role, " + role + ")";
    }
}
