using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.Routing;

public static class StatusPage
{
    public static void MapStatusPage(this IEndpointRouteBuilder routes)
    {
        routes.MapGet("/status", () => Results.Content("<h1>Up</h1>", "text/html; charset=utf-8"));
    }
}
