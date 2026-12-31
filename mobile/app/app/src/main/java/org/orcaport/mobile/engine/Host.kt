package org.orcaport.mobile.engine

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.runBlocking
import org.json.JSONObject

/** A question the engine is waiting on (a message box, the unsaved changes dialog ...). */
class Ask(val request: JSONObject) {
    internal val answer = CompletableDeferred<JSONObject>()
    fun reply(a: JSONObject) { answer.complete(a) }
}

class EngineEvent(val kind: String, val data: JSONObject)

/**
 * Callbacks of the native core (mobile/core/src/Host.cpp). onEvent may come from any thread; onAsk blocks the
 * calling engine thread until the UI answers, like a modal dialog on the desktop.
 */
class Host {
    // without a limit: a plugin can send hundreds at once, and a lost "closed" or "finished" leaves the app waiting
    private val queue = Channel<EngineEvent>(Channel.UNLIMITED)
    /** for the one reader in AppState, in the order they came */
    val events = queue.receiveAsFlow()
    /** what came before anybody read: the app has asked for the state itself since */
    fun forgetEvents() { while (queue.tryReceive().isSuccess) Unit }
    /** the questions waiting for an answer, oldest first; the UI shows the first one */
    val asks = MutableStateFlow<List<Ask>>(emptyList())

    @Suppress("unused") // called from JNI
    fun onEvent(kind: String, data: String) {
        tap?.invoke(kind, data)
        queue.trySend(EngineEvent(kind, runCatching { JSONObject(data) }.getOrElse { JSONObject() }))
    }

    @Suppress("unused") // called from JNI
    fun onAsk(request: String): String {
        val ask = Ask(JSONObject(request))
        // the engine and a slicing can ask at the same time
        asks.update { it + ask }
        val a = runBlocking { ask.answer.await() }
        asks.update { it - ask }
        return a.toString()
    }

    companion object {
        /** the test bridge of debug builds listens here */
        @Volatile var tap: ((kind: String, data: String) -> Unit)? = null
    }
}
