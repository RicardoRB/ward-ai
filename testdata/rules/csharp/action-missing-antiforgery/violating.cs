using Microsoft.AspNetCore.Mvc;

public class AccountsController : Controller
{
    [HttpPost]
    public IActionResult Transfer(string to, decimal amount)
    {
        return Ok();
    }

    [HttpDelete("{id}")]
    public IActionResult Close(int id)
    {
        return Ok();
    }

    [Microsoft.AspNetCore.Mvc.HttpPut]
    public IActionResult Rename(int id, string name)
    {
        return Ok();
    }

    [HttpPatch, Authorize]
    public IActionResult Patch(int id)
    {
        return Ok();
    }
}
