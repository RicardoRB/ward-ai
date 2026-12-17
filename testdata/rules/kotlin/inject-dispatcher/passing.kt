package fixture

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

class Loader(private val name: String, private val io: Any = Dispatchers.IO) {
    suspend fun load(): String = withContext(io) {
        name
    }
}

annotation class Provides

object DispatchersModule {
    @Provides
    fun providesIoDispatcher(): CoroutineDispatcher = Dispatchers.IO

    @dagger.Provides @Singleton
    fun providesDefaultDispatcher(): CoroutineDispatcher = Dispatchers.Default

    @Provides
    internal fun providesUnconfined(): CoroutineDispatcher = Dispatchers.Unconfined
}
// suspend fun load(): String = withContext(Dispatchers.IO) {
val ward1032_0 = "suspend fun load(): String = withContext(Dispatchers.IO) {"
