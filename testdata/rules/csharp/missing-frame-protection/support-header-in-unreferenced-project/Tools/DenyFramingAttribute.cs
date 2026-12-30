using Microsoft.AspNetCore.Mvc.Filters;

public sealed class DenyFramingAttribute : ActionFilterAttribute
{
    public override void OnResultExecuting(ResultExecutingContext context)
    {
        context.HttpContext.Response.Headers["X-Frame-Options"] = "DENY";
    }
}
