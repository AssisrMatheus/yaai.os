package os.yaai.tv

import android.util.JsonReader
import android.util.JsonToken
import java.io.IOException

// spec: docs/specs/twitch-chat.spec.md#emotes
private val sevenId = Regex("[0-9A-HJKMNP-TV-Z]{26}|[0-9a-f]{24}")

internal fun sevenEmote(code: String, id: String, animated: Boolean): ChatEmote? =
    if (code.length in 1..64 && code.none(Char::isWhitespace) && sevenId.matches(id))
        ChatEmote(id, animated, seven = true) else null

/** Skip profile, owner and file metadata without constructing a JSON tree on the Shield. */
internal fun sevenCatalogue(bytes: ByteArray): Map<String, ChatEmote> {
    val entries = mutableMapOf<String, ChatEmote>()
    try {
        JsonReader(bytes.inputStream().reader()).use { reader ->
            reader.fields { key ->
                if (key != "emote_set" || reader.peek() != JsonToken.BEGIN_OBJECT) reader.skipValue()
                else reader.fields { field ->
                    if (field != "emotes") reader.skipValue()
                    else {
                        reader.beginArray()
                        while (reader.hasNext() && entries.size < 2048) reader.emote(entries)
                        if (reader.hasNext()) return entries
                        reader.endArray()
                    }
                }
            }
        }
    } catch (_: IOException) {
        return emptyMap()
    } catch (_: IllegalStateException) {
        return emptyMap()
    }
    return entries
}

private inline fun JsonReader.fields(visit: (String) -> Unit) {
    beginObject()
    while (hasNext()) visit(nextName())
    endObject()
}

private fun JsonReader.emote(entries: MutableMap<String, ChatEmote>) {
    var name = ""
    var id = ""
    var animated = false
    fields { field ->
        when {
            field == "name" && peek() == JsonToken.STRING -> name = nextString()
            field == "id" && peek() == JsonToken.STRING -> id = nextString()
            field == "data" && peek() == JsonToken.BEGIN_OBJECT -> fields {
                if (it == "animated" && peek() == JsonToken.BOOLEAN) animated = nextBoolean()
                else skipValue()
            }
            else -> skipValue()
        }
    }
    sevenEmote(name, id, animated)?.let { entries[name] = it }
}
