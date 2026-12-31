using Microsoft.AspNetCore.Mvc;

[Vendor.SecurityHeaders]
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
        return this.View("Login");
    }
}
