package local.snotes.companion;

import org.json.JSONArray;
import java.io.File;

interface SyncStore {
    interface Progress { void transferred(long bytes); }
    String account() throws Exception;
    JSONArray list() throws Exception;
    void upload(String key, File file, Progress progress) throws Exception;
    void rename(String key, String destination) throws Exception;
    void delete(String key) throws Exception;
    void download(String key, File file) throws Exception;
}
