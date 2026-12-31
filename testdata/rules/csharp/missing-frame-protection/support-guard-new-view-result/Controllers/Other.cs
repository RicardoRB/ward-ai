using Microsoft.AspNetCore.Mvc;

public static class Views
{
    public static IActionResult Error() => new ViewResult { ViewName = "Error" };
}
