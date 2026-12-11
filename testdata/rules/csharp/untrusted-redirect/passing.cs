
using Microsoft.AspNetCore.Mvc;

public class SampleController : ControllerBase
{
    public IActionResult Home()
    {
        return Redirect("/home");
    }

    public IActionResult Local()
    {
        var next = Request.Query["next"];
        return LocalRedirect(next);
    }

    public IActionResult Show()
    {
        var next = Request.Query["next"];
        // return Redirect(next);
        return Content("Redirect(" + next + ")");
    }
}
