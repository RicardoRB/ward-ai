public class Level0 { }
public class Level1 : Level0 { }
public class Level2 : Level1 { }
public class Level3 : Level2 { }
public class Level4 : Level3 { }
public class Level5 : Level4 { }
public class Level6 : Level5 { }

public interface IMarker { }
public class WithInterface : Level5, IMarker { }
