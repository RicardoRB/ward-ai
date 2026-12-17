using System;
using Microsoft.AspNetCore.Mvc;
using Microsoft.Extensions.Logging;

public class PageController : ControllerBase
{
    private readonly ILogger logger;

    public IActionResult Generic()
    {
        try
        {
            Run();
            return Ok();
        }
        catch (Exception ex)
        {
            logger.LogError(ex, "failed");
            return Problem("An error occurred. Please try again later.");
        }
    }

    public IActionResult Counted()
    {
        try
        {
            Run();
            return Ok();
        }
        catch (Exception ex)
        {
            var kind = ex.GetType().Name;
            Console.WriteLine(ex.Message);
            return StatusCode(500, "error");
        }
    }

    public IActionResult Other(Note note)
    {
        return Ok(note.Message);
    }

    private void Run()
    {
    }
}

public class Note
{
    public string Message { get; set; }
}
