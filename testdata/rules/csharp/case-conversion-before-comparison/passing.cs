using System;

public class Names
{
    public bool Check(string a, string b)
    {
        var x = a.Equals(b, StringComparison.OrdinalIgnoreCase);
        var y = a.ToLower();
        return x && y.Length > 0 && a == b;
    }

    // var x = a.ToLower() == b;
    private string text = "var x = a.ToLower() == b;";
}

public class Store
{
    private DbSet<User> users;

    public IQueryable<User> Active { get; set; }

    private Expression<Func<User, bool>> admin = u => u.Name.ToLower() == "admin";

    public void Find(IQueryable<User> query, string name)
    {
        var a = users.Where(u => u.Name.ToLower() == name);
        var b = query.OrderBy(u => u.Id).Where(u => u.Name.ToUpper() == name);
        var c = Active.Any(u => u.Name.ToLowerInvariant() == name);
        var d = from u in users where u.Name.ToLower() == name select u;
        var e = users.AsNoTracking().FirstOrDefault(u => u.Name.ToLower() == name);
    }
}
