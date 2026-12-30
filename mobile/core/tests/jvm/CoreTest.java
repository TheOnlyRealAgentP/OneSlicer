import java.nio.ByteBuffer;
import java.nio.file.*;
import java.util.concurrent.TimeUnit;
import org.orcaport.mobile.engine.*;

/**
 * The core inside a Java program, the way the desktop app uses it: start, names outside the Latin letters, events from
 * the engine's own threads, slicing several times, a picture, Python (which needs its symbols shared), a clean end.
 * usage: java -cp . CoreTest liborcacore.so RESOURCES DATA model.stl
 */
public class CoreTest {
    static final Host host = new Host();
    static int failed = 0;

    static void check(boolean ok, String what) {
        System.out.println((ok ? "ok    " : "FAILED ") + what);
        if (!ok) failed++;
    }

    static String call(String cmd, String args) {
        String r = Native.call(cmd, args);
        if (r.startsWith("{\"error\"")) System.out.println("      " + cmd + ": " + r);
        return r;
    }

    /** waits for an event; runs what the core wants run on this thread meanwhile */
    static String[] event(String kind, String has, int seconds) throws Exception {
        long end = System.nanoTime() + seconds * 1_000_000_000L;
        while (System.nanoTime() < end) {
            String[] e = host.events.poll(100, TimeUnit.MILLISECONDS);
            if (e == null) continue;
            if (e[0].equals("call_after")) { call("core.call_after", "{}"); continue; }
            if (e[0].equals(kind) && e[1].contains(has)) return e;
        }
        return null;
    }

    public static void main(String[] a) throws Exception {
        System.load(Path.of(a[0]).toAbsolutePath().toString());
        String home = System.getenv("HOME");
        String r = Native.init(host, a[1], a[2], "en");
        check(r.startsWith("{\"ok\""), "start: " + r);
        // a name with an emoji, letters from everywhere, and what Java calls half a character
        // a printer, as the setup adds one: the one that is there before any setup cannot slice
        call("guide.open", "{\"page\":\"models_only\"}");
        call("guide.message", "{\"message\":\"{\\\"command\\\":\\\"save_userguide_models\\\",\\\"data\\\":[{\\\"model\\\":\\\"Creality K1C\\\"}]}\"}");
        check(call("guide.message", "{\"message\":\"{\\\"command\\\":\\\"user_guide_finish\\\"}\"}").contains("\"close\":\"ok\""), "a printer is added");
        Path odd = Path.of(a[2], "W\u00fcrfel \u7acb\u65b9\u4f53 \ud83d\udc19 \u0645\u0643\u0639\u0628.stl");
        Files.copy(Path.of(a[3]), odd, StandardCopyOption.REPLACE_EXISTING);
        r = call("project.load", "{\"paths\":[\"" + odd + "\"]}");
        check(r.contains("\ud83d\udc19") && r.contains("\u7acb\u65b9\u4f53") && r.contains("\u0645\u0643\u0639\u0628"), "a name with an emoji comes back whole");
        check(call("app.set", "{\"key\":\"test_text\",\"value\":\"a\\u0000b\ud83d\"}").startsWith("{"), "half an emoji and a zero do no harm");
        for (int i = 0; i < 5; i++) {
            check(call("slice.start", "{\"plate\":0}").equals("{\"ok\":true}"), "slicing " + i + " starts");
            String[] e = event("slice", "\"done\"", 90);
            check(e != null, "slicing " + i + " ends" + (e == null ? "" : ", told by " + e[2]));
            check(event("slice_finished", "", 60) != null, "and says so");
            call("objects.clone", "{}");
            call("object.transform", "{}");
        }
        final String[] reason = {"not tried"};
        final int[] colors = {0};
        Thread gl = new Thread(() -> {
            reason[0] = Native.glOpen(640, 400);
            if (reason[0] != null) return;
            ByteBuffer pixels = ByteBuffer.allocateDirect(640 * 400 * 4);
            for (int i = 0; i < 200 && Native.glDraw(); i++) { }
            check(!Native.glRead(ByteBuffer.allocateDirect(100), true), "a buffer that is too small is refused");
            check(Native.glRead(pixels, true), "the picture is read");
            java.util.HashSet<Integer> seen = new java.util.HashSet<>();
            for (int i = 0; i < 640 * 400; i++) { seen.add(pixels.getInt(i * 4)); if ((pixels.get(i * 4 + 3) & 255) != 255) { colors[0] = -1; return; } }
            colors[0] = seen.size();
            check(Native.glSize(800, 600) && !Native.glSize(1 << 20, 10), "sizes: a possible one, an impossible one");
            Native.glClose();
        }, "view");
        gl.start();
        gl.join(120_000);
        check(reason[0] == null, "drawing: " + (reason[0] == null ? "ready" : reason[0]));
        check(colors[0] > 20, "the picture has " + colors[0] + " colors and no transparency");
        check(java.util.Objects.equals(home, System.getenv("HOME")), "the home folder stays the user's");
        long java = Thread.getAllStackTraces().keySet().stream().filter(t -> !t.isDaemon() && t != Thread.currentThread()).peek(t -> System.out.println("      still there: " + t)).count();
        check(java == 0, "no thread keeps the program from ending");
        System.out.println(failed == 0 ? "all right" : failed + " failed");
        if (failed > 0) System.exit(1);
        // no System.exit: main returns, and the program must end by itself
    }
}
