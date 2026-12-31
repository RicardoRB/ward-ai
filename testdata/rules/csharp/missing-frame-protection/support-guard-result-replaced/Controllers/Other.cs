using Microsoft.AspNetCore.Mvc.Filters;

public class LateFilter : ResultFilterAttribute
{
    public void Replace(ResultExecutingContext context, Controller controller)
    {
        context.Result = controller.Error();
    }
}
