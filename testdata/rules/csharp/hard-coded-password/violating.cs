public class Settings
{
    private const string DatabasePassword = "s3cret-value";
    public string AdminPwd { get; set; } = "hunter2value";
    private string password = "changeit";

    public void Fill(Account account)
    {
        account.Password = "welcome1";
        var other = new Account { Password = "initial99" };
        var third = new Account() { Password = "initial99" };
        string userPassword = "abc12345";
    }
}

public class Account
{
    public string Password { get; set; }
}

public class Mixed
{
    public const string Password = "password1";
    private const string UserPassword = "Secret99";
    public const string Pwd = "hunter2";
}

public class PlaceholderValues
{
    private const string DbPassword = "Password";
    public const string UserPasswd = "passwd";
    public string AdminPwd { get; set; } = "pwd";
    public const string PwdPassword = "hunter2";
    public const string PasswordPwd = "abc";
}
