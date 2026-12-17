using System;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Mvc;

public class PageController : ControllerBase
{
    public void Write()
    {
        try
        {
            Run();
        }
        catch (Exception e)
        {
            Response.Write(e.ToString());
        }
    }

    public IActionResult Message()
    {
        try
        {
            Run();
            return Ok();
        }
        catch (InvalidOperationException problem)
        {
            return BadRequest(problem.Message);
        }
    }

    public IActionResult Trace()
    {
        try
        {
            Run();
            return Ok();
        }
        catch (Exception ex)
        {
            var detail = "failed at " + ex.StackTrace;
            return Content(detail);
        }
    }

    private void Run()
    {
    }
}
