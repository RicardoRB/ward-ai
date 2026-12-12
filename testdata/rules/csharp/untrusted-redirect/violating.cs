
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public IActionResult Go()
    {
        var next = Request.Query["next"];
        return Redirect(next);
    }

    public void Leave()
    {
        var next = Request.Query["next"];
        Response.Redirect(next);
    }

    public IActionResult Relay()
    {
        var next = Request.Query["next"];
        return Send(next);
    }

    private IActionResult Send(string address)
    {
        return RedirectPermanent(address);
    }
}
