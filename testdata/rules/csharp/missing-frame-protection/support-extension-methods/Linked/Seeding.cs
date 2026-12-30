using Microsoft.AspNetCore.Builder;
using Microsoft.Extensions.DependencyInjection;
using System.Threading.Tasks;

public static class Database
{
    public static void Prepare(WebApplication app)
    {
        using var scope = app.Services.CreateScope();
    }

    public static Task SeedAsync(this IHost host) => Task.CompletedTask;
}
