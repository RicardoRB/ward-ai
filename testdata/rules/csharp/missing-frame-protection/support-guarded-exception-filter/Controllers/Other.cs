using Microsoft.AspNetCore.Mvc;
using Microsoft.AspNetCore.Mvc.Filters;

public class Failure : IExceptionFilter
{
    public void OnException(ExceptionContext context)
    {
        context.Result = new StatusCodeResult(500);
    }
}
