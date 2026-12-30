package org.orcaport.mobile.engine;

import java.util.concurrent.LinkedBlockingQueue;

/** What the core calls, from any thread. */
public class Host {
    public final LinkedBlockingQueue<String[]> events = new LinkedBlockingQueue<>();
    public final LinkedBlockingQueue<String> asked = new LinkedBlockingQueue<>();
    public String answer = "{}";

    public void onEvent(String kind, String data) { events.add(new String[] {kind, data, Thread.currentThread().getName()}); }
    public String onAsk(String request) { asked.add(request); return answer; }
}
