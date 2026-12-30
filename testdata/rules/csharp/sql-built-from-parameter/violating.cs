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
