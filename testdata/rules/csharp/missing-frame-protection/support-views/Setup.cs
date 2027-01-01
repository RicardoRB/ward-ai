using Microsoft.Extensions.DependencyInjection;

public static class Setup
{
    public static IServiceCollection AddAcmeWeb(this IServiceCollection services)
    {
        services.AddControllersWithViews();
        return services;
    }
}
