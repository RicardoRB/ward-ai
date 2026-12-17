public class Level0 { }
public class Level1 : Level0 { }
public class Level2 : Level1 { }
public class Level3 : Level2 { }
public class Level4 : Level3 { }

public interface IA { }
public interface IB : IA { }
public interface IC : IB { }
public interface ID : IC { }
public interface IE : ID { }
public interface IF : IE { }
public class Implementer : Level0, IF { }

public class Failure : System.InvalidOperationException { }
public class WiderFailure : Failure { }
