using System;
using Windows.Media.Control;

class Program {
    static string Esc(string s) {
        if (s == null) return "";
        return s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n").Replace("\r", "\\r").Replace("\t", "\\t");
    }
    static void Main() {
        // Force UTF-8 output so Turkish (and other non-ASCII) characters survive
        // when the output is redirected and read by Node.js.
        try { Console.OutputEncoding = new System.Text.UTF8Encoding(false); } catch { }
        try {
            var op = GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
            while (op.Status == Windows.Foundation.AsyncStatus.Started) {
                System.Threading.Thread.Sleep(50);
            }
            var mgr = op.GetResults();
            var sessions = mgr.GetSessions();
            Console.Write("[");
            bool first = true;
            foreach (var s in sessions) {
                try {
                    if (!first) Console.Write(",");
                    first = false;
                    string title = "", artist = "";
                    double pos = 0, dur = 0;
                    int status = 0;
                    try {
                        var propsOp = s.TryGetMediaPropertiesAsync();
                        while (propsOp.Status == Windows.Foundation.AsyncStatus.Started) System.Threading.Thread.Sleep(50);
                        var props = propsOp.GetResults();
                        if (props != null) { title = props.Title; artist = props.Artist; }
                    } catch { }
                    try {
                        var tl = s.GetTimelineProperties();
                        pos = tl.Position.TotalSeconds;
                        dur = tl.EndTime.TotalSeconds;
                    } catch { }
                    try {
                        var pb = s.GetPlaybackInfo();
                        if (pb != null) status = (int)pb.PlaybackStatus;
                    } catch { }
                    Console.Write("{\"aumid\":\"" + Esc(s.SourceAppUserModelId) + "\",\"title\":\"" + Esc(title) + "\",\"artist\":\"" + Esc(artist) + "\",\"position\":" + pos.ToString("F3", System.Globalization.CultureInfo.InvariantCulture) + ",\"duration\":" + dur.ToString("F3", System.Globalization.CultureInfo.InvariantCulture) + ",\"status\":" + status + "}");
                } catch { }
            }
            Console.WriteLine("]");
        } catch (Exception) {
            Console.WriteLine("[]");
        }
    }
}
