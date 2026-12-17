using Microsoft.AspNetCore.Builder;

public class Startup
{
    public static void Main(string[] args)
    {
        // the header X-Frame-Options is not set anywhere
        var builder = WebApplication.CreateBuilder(args);
        var app = builder.Build();
        app.UseStaticFiles();
        app.Run();
    }
}
