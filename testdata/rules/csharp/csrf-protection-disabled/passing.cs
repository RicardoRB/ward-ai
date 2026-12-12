using Microsoft.AspNetCore.Mvc;

public class FormController : Controller
{
    [ValidateAntiForgeryToken]
    public IActionResult Save()
    {
        return Ok();
    }

    public string Describe()
    {
        // [IgnoreAntiforgeryToken]
        return "[IgnoreAntiforgeryToken] DisableAntiforgery()";
    }
}
