using Microsoft.AspNetCore.Mvc;

public class FormController : Controller
{
    [IgnoreAntiforgeryToken]
    public IActionResult Save()
    {
        return Ok();
    }

    public void Configure(MvcOptions options)
    {
        options.Filters.Add(new IgnoreAntiforgeryTokenAttribute());
    }

    public void Map(Microsoft.AspNetCore.Builder.RouteHandlerBuilder endpoint)
    {
        endpoint.DisableAntiforgery();
    }
}
