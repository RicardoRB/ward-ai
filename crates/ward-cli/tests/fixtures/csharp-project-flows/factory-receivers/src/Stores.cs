namespace App.Data;

public class Stores : IStores
{
    public static ProductStore Create() => new ProductStore();

    public static AuditLog Log() => new AuditLog();

    public static object Anything() => new ProductStore();

    public ProductStore Make() => new ProductStore();

    public Task<ProductStore> OpenAsync() => Task.FromResult(new ProductStore());
}
