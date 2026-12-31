using System.Data.SqlClient;

public class Users
{
    private const string Table = "users";

    public void Whole(SqlCommand command, string filter)
    {
        command.CommandText = "select * from " + Table;
        if (filter != null)
        {
            command.CommandText += filter;
        }
    }
}
