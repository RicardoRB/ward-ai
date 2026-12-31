using System.Data.SqlClient;

public class Orders
{
    public object Find(SqlConnection connection, string customer)
    {
        var command = new SqlCommand("SELECT * FROM orders WHERE customer = '" + customer + "'", connection);
        return command.ExecuteScalar();
    }

    public void Run(SqlCommand command, string table)
    {
        command.CommandText = "DELETE FROM " + table;
    }
}

public class Changing
{
    private static readonly string Table = "orders";
    private const string Prefix = "DELETE FROM ";

    public void Run(SqlCommand command, string column)
    {
        command.CommandText = "DELETE FROM " + Table; // stays
        var table = column;
        command.CommandText = "DELETE FROM " + table; // stays
    }
}

public class NotWhole
{
    private const string Table = "users";
    private const string Quote = "'x'";
    private const string Where = " where id = {id}";

    public object Run(SqlConnection c, bool all, string id)
    {
        var a = new SqlCommand(all ? "select 1" + Table : "select * from u where id = " + id, c);
        var b = new SqlCommand(string.Format("select * from " + Table + " where id = {0}", id), c);
        var d = new SqlCommand("select " + Table + Quote.Replace("x", id), c);
        var e = new SqlCommand("select * from " + Table + Where.Replace("{id}", id), c);
        e.CommandText = "select * from " + Table + Where.Replace("{id}", id);
        return d;
    }
}

public class Appended
{
    private const string Table = "users";

    public void Grow(SqlConnection c, string id)
    {
        var a = new SqlCommand("select * from " + Table, c);
        a.CommandText += " where id = " + id;
    }

    public void Join(SqlConnection c, string id)
    {
        var a = new SqlCommand("select * from " + Table, c);
        a.CommandText = a.CommandText + " where id = " + id;
    }

    public void Whole(SqlCommand command, string filter)
    {
        command.CommandText = "select * from " + Table;
        if (filter != null)
        {
            command.CommandText += filter;
        }
    }
}
