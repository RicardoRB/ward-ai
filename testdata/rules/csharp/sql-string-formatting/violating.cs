using System.Data.SqlClient;

public class Orders
{
    public object Find(SqlConnection connection, string customer)
    {
        var command = new SqlCommand($"SELECT * FROM orders WHERE customer = '{customer}'", connection);
        return command.ExecuteScalar();
    }

    public void Run(Microsoft.EntityFrameworkCore.DbContext context, string name)
    {
        context.Database.ExecuteSqlRaw($"DELETE FROM carts WHERE owner = '{name}'");
    }
}
