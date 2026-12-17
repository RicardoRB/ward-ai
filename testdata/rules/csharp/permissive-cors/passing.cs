using Microsoft.AspNetCore.Cors.Infrastructure;

public class Setup
{
    public void Configure(CorsOptions options)
    {
        options.AddPolicy("shop", policy => policy.WithOrigins("https://shop.example-shop.test").AllowAnyMethod());
        options.AddPolicy("none", policy => policy.AllowAnyMethod());
    }

    public string Describe()
    {
        // policy.AllowAnyOrigin()
        return "policy.AllowAnyOrigin() policy.WithOrigins(\"*\")";
    }
}
