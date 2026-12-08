package fixture

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

class Loader(private val name: String, private val io: Any = Dispatchers.IO) {
    suspend fun load(): String = withContext(Dispatchers.IO) {
        name
    }
}

object Plain {
    fun providesIoDispatcher(): CoroutineDispatcher = Dispatchers.IO
}
