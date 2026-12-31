using Microsoft.AspNetCore.Mvc;

[SecurityHeaders]
public class HomeController : Controller
{
    public IActionResult Index()
    {
        return View();
    }
}

public class AccountController : HomeController
{
    public IActionResult Login()
    {
        return PartialView("Login");
    }
}
