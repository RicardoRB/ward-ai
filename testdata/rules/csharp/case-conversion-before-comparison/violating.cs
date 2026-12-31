public class Names
{
    public bool Check(string a, string b)
    {
        var x = a.ToLower() == b;
        var y = a == b.ToUpperInvariant();
        return a.ToLowerInvariant().Equals(b) || a.ToUpper().StartsWith(b) || x || y;
    }
}

public class Memory
{
    private List<User> users;
    private Func<User, bool> admin = u => u.Name.ToLower() == "admin"; // stays

    public void Find(IQueryable<User> query, string name)
    {
        var a = users.Where(u => u.Name.ToLower() == name); // stays
        var b = query.ToList().Where(u => u.Name.ToUpper() == name); // stays
        var c = from u in users where u.Name.ToLower() == name select u; // stays
        var d = name.ToLower() == "x"; // stays
    }
}
