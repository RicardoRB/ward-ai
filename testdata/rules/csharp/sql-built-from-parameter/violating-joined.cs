using System.Data.SqlClient;

public class Users
{
    private const string Table = "users";

    public void Join(SqlConnection c, string id)
    {
        var command = new SqlCommand("select * from " + Table, c);
        command.CommandText = command.CommandText + " where id = " + id;
    }
}
