
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public void Mark()
    {
        var token = Request.Query["token"];
        Response.Headers.Append("X-Trace", token);
    }

    public void Name()
    {
        var name = Request.Headers["X-Name"];
        Response.Headers.Add("X-Name", name);
    }

    public void Relay()
    {
        var token = Request.Query["token"];
        Write(token);
    }

    private void Write(string value)
    {
        Response.Headers.Append("X-Value", value);
    }
}
