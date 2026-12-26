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

public class Keys
{
    public const string Password = "password";
    private const string FormFieldPassword = "Password";
    private const string _password = "PASSWORD";
    public const string QueryPasswd = "passwd";
    public string HeaderPwd { get; set; } = "pwd";
    public const string PwdPassword = "pwd";
    private const string PasswordPwd = "password";
    private const string _pwd_passwd = "PASSWD";

    public void Fill(Account account)
    {
        string password = "password";
        account.Password = "Password";
        var other = new Account { Password = "password" };
    }
}
