public class Settings
{
    private const string PasswordKey = "Database:Password";
    public string AdminPwd { get; set; } = "";
    private string password = "";
    private readonly string label = "Enter your password";

    public void Fill(Account account, string value)
    {
        account.Password = value;
        var other = new Account { Password = System.Environment.GetEnvironmentVariable("ACCOUNT_PASSWORD") };
        string userName = "admin";
    }

    public string Describe()
    {
        // string password = "changeit";
        return "string password = changeit;";
    }
}

public class Account
{
    public string Password { get; set; }
}
