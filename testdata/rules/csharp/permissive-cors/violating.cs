using Microsoft.AspNetCore.Cors.Infrastructure;

public class Setup
{
    public void Configure(CorsOptions options)
    {
        options.AddPolicy("open", policy => policy.AllowAnyOrigin().AllowAnyMethod());
        options.AddPolicy("star", policy => policy.WithOrigins("*"));
        options.AddPolicy("any", policy => policy.SetIsOriginAllowed(_ => true));
    }
}
