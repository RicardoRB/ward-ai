using System.Data.SqlClient;

public class Orders
{
    public object Find(SqlConnection connection, string customer)
    {
        var command = new SqlCommand("SELECT * FROM orders WHERE customer = @customer", connection);
        command.Parameters.AddWithValue("@customer", customer);
        return command.ExecuteScalar();
    }

    public void Run(Microsoft.EntityFrameworkCore.DbContext context, string name)
    {
        context.Database.ExecuteSqlInterpolated($"DELETE FROM carts WHERE owner = {name}");
    }

    public object Constant(SqlConnection connection)
    {
        var command = new SqlCommand($"SELECT * FROM orders WHERE status = {1} AND kind = {"open"}", connection);
        return command.ExecuteScalar();
    }

    public string Describe()
    {
        // new SqlCommand($"SELECT {column}")
        return "new SqlCommand($\"SELECT {column}\")";
    }
}
