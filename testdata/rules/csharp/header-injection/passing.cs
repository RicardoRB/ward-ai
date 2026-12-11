
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Mark()
    {
        Response.Headers.Append("X-Trace", "fixed");
    }

    public void Count()
    {
        var count = int.Parse(Request.Query["count"]);
        Response.Headers.Append("X-Count", count.ToString());
    }

    public string Show()
    {
        var token = Request.Query["token"];
        // Response.Headers.Append("X-Trace", token);
        return "Response.Headers.Append(X-Trace, " + token + ")";
    }
}
