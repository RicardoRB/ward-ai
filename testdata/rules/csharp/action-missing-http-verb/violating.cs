using Microsoft.AspNetCore.Mvc;

public class OrdersController : Controller
{
    public IActionResult Delete(int id)
    {
        return Ok();
    }

    public IActionResult UpdateAddress(int id, string address)
    {
        return Ok();
    }

    public IActionResult Create(string name)
    {
        return Ok();
    }

    [Authorize]
    public IActionResult RemoveItem(int order, int item)
    {
        return Ok();
    }
}

public class AsyncController : Controller
{
    public async System.Threading.Tasks.Task<IActionResult> DeleteAsync(int id)
    {
        return Ok();
    }
}
