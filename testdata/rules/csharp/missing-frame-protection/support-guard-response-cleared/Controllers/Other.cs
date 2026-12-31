using Microsoft.AspNetCore.Http;

public static class Embedding
{
    public static void Reset(HttpContext httpContext, HttpResponse response)
    {
        httpContext.Response.Clear();
    }
}
