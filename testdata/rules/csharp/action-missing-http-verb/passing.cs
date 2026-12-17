using Microsoft.AspNetCore.Mvc;

public class OrdersController : Controller
{
    [HttpPost]
    public IActionResult Delete(int id)
    {
        return Ok();
    }

    [HttpGet]
    public IActionResult Edit(int id)
    {
        return View();
    }

    public IActionResult Edit(int id, string name)
    {
        return Ok();
    }

    public IActionResult Create()
    {
        return View();
    }

    public IActionResult Index(int page)
    {
        return View();
    }

    public IActionResult Details(int id)
    {
        return View();
    }

    public IActionResult Updated(int id)
    {
        return View();
    }

    [AcceptVerbs("POST")]
    public IActionResult Remove(int id)
    {
        return Ok();
    }

    [NonAction]
    public void SaveCache(int id)
    {
    }

    public static IActionResult DeleteAll(int id)
    {
        return null;
    }

    private IActionResult Submit(int id)
    {
        return Ok();
    }

    [Route("orders/cancel")]
    public IActionResult Cancel(int id)
    {
        return Ok();
    }
}

[ApiController]
public class ApiOrdersController : ControllerBase
{
    public IActionResult Delete(int id)
    {
        return Ok();
    }
}

public class Helpers
{
    public IActionResult Delete(int id)
    {
        return null;
    }
}

public class ViewModelsController : Controller
{
    public ScopeViewModel CreateScopeViewModel(string name, bool check)
    {
        return null;
    }

    public async System.Threading.Tasks.Task<IActionResult> Index(int page)
    {
        return View();
    }
}
