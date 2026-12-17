using Microsoft.AspNetCore.Mvc;

public class AccountsController : Controller
{
    [HttpPost]
    [ValidateAntiForgeryToken]
    public IActionResult Transfer(string to, decimal amount)
    {
        return Ok();
    }

    [HttpGet]
    public IActionResult Show(int id)
    {
        return View();
    }

    [HttpPost, ValidateAntiForgeryToken]
    public IActionResult Close(int id)
    {
        return Ok();
    }

    [HttpPost]
    [IgnoreAntiforgeryToken]
    public IActionResult Hook(string body)
    {
        return Ok();
    }

    [NonAction]
    [HttpPost]
    public IActionResult Helper(string body)
    {
        return Ok();
    }

    [HttpPost]
    private IActionResult Hidden(string body)
    {
        return Ok();
    }
}

[AutoValidateAntiforgeryToken]
public class GuardedController : Controller
{
    [HttpPost]
    public IActionResult Save(string name)
    {
        return Ok();
    }
}

[ApiController]
public class ApiAccountsController : ControllerBase
{
    [HttpPost]
    public IActionResult Save(string name)
    {
        return Ok();
    }
}

[ApiController]
public class ApiViewsController : Controller
{
    [HttpPost]
    public IActionResult Save(string name)
    {
        return Ok();
    }
}

public class PlainController
{
    [HttpPost]
    public IActionResult Save(string name)
    {
        return null;
    }
}
