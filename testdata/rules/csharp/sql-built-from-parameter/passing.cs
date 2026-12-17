using System.Data.SqlClient;

public class Orders
{
    public object Find(SqlConnection connection, string customer)
    {
        var command = new SqlCommand("SELECT * FROM orders WHERE customer = @customer", connection);
        command.Parameters.AddWithValue("@customer", customer);
        return command.ExecuteScalar();
    }

    public void Run(SqlCommand command)
    {
        command.CommandText = "DELETE FROM " + "carts";
    }

    public string Describe()
    {
        // new SqlCommand("SELECT " + column)
        return "new SqlCommand(SELECT + column)";
    }
}
