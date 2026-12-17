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
