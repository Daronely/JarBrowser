//! The browser's VPN panel — a compact DOCK at the bottom of the window
//! (not a tab, not a page): pick a config, connect, live stats inline.
//! Toggled by the toolbar bolt / Ctrl+P. Full management (add/delete,
//! settings) lives in the LAUNCHER's VPN section.

use crate as jbl;
use crate::ui;
use crate::vpn::VpnService;
use std::sync::Arc;

/// Height of the dock, logical px (used by main.rs to inset the tabs).
pub const DOCK_H: f64 = 132.0;

pub fn vpn_page(app: &jbl::App, vpn: &Arc<VpnService>) -> String {
    let accent = crate::color_hex(app.color);
    let st = vpn.current().map(|h| h.status());
    let saved = vpn.configs();

    let (state_label, dot) = match st.as_ref().map(|s| s.state.as_str()) {
        Some("connected") => ("Connected", "#22c55e"),
        Some("connecting") => ("Connecting…", "#f59e0b"),
        Some("error") => ("Error", "#ef4444"),
        _ => ("Off", "#9aa3b2"),
    };
    let stats = st.as_ref().map(|s| s.stats).unwrap_or_default();
    let name = st.as_ref().map(|s| s.name.clone()).unwrap_or_default();
    let kind = st.as_ref().map(|s| s.kind.clone()).unwrap_or_default();
    let error = st.as_ref().filter(|s| !s.error.is_empty()).map(|s| s.error.clone());

    let now = crate::vpn::stats::now_ms();
    let up = crate::vpn::stats::uptime_h(stats.since_ms, now);
    let ping = crate::vpn::stats::ping_h(stats.ping_ms);
    // bytes_h, not speed_h: the markup already appends "/s" (speed_h added
    // a second one — the dock showed "1.5 KB/s/s" until the first tick)
    let speed = crate::vpn::stats::bytes_h(stats.speed);

    // config picker: one row per saved config, the active one highlighted.
    // Rows are addressed by their full `name:server:port` key (data-key) and
    // labelled from the parsed config — splitting the key on ':' truncated
    // every name that contains a colon ("US: New York" -> "US").
    let mut rows = String::new();
    for (key, raw) in &saved {
        let parsed = crate::vpn::parse_config(raw).ok();
        let label = parsed
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "config".into());
        let hint = parsed
            .as_ref()
            .map(|c| format!("{} · {}:{}", c.kind_str(), c.server, c.port))
            .unwrap_or_default();
        let on = st.as_ref().map(|s| s.key == *key).unwrap_or(false);
        rows.push_str(&format!(
            r#"<button class="pick{on}" data-cmd="vpnconnectsaved" data-key="{k}" title="{h}">
  <span class="p-dot{on}"></span>
  <span class="p-name">{l}</span>
  <span class="p-hint">{h}</span>
</button>"#,
            on = if on { " on" } else { "" },
            k = ui::esc(key),
            l = ui::esc(&label),
            h = ui::esc(&hint),
        ));
    }
    if rows.is_empty() {
        rows = r#"<span class="empty">No saved configs — add one in the launcher's VPN section.</span>"#.into();
    }

    let extra = r#"
html,body { height:100%; }
#dock { position:fixed; inset:0; display:flex; flex-direction:column; font-size:12.5px; }
#dock .head { display:flex; align-items:center; gap:10px; padding:8px 14px 0; }
#dock .head .t { display:flex; align-items:center; gap:8px; font-weight:660; font-size:12px;
  color:#c6d0dc; letter-spacing:.01em; }
#dock .head .dot { width:9px; height:9px; border-radius:50%; background:VARSTATE; flex-shrink:0; }
#dock .head .state { font-weight:640; color:#e6edf3; font-size:12.5px; }
#dock .head .meta { color:#718093; font-size:.74rem; overflow:hidden; text-overflow:ellipsis;
  white-space:nowrap; max-width:220px; }
#dock .head .grow { flex:1; }
#dock .stats { display:flex; gap:14px; color:#718093; font-size:.72rem; align-items:center; }
#dock .stats b { color:#dbe3ec; font-weight:640; }
#dock .btns { display:flex; gap:7px; }
#dock .cont { display:flex; align-items:center; gap:8px; padding:9px 14px 10px; overflow-x:auto; }
.pick { display:flex; align-items:center; gap:8px; flex-shrink:0; font:inherit; font-size:12px;
  padding:7px 13px; background:#0f141f; border:1.5px solid #1e2634; border-radius:999px;
  cursor:pointer; transition:border-color .13s, transform .1s; }
.pick:hover { border-color:var(--jb); transform:translateY(-1px); }
.pick.on { border-color:#1f4633; background:#0f1815; }
.p-dot { width:7px; height:7px; border-radius:50%; background:#2c3546; flex-shrink:0; }
.p-dot.on { background:#22c55e; }
.p-name { font-weight:640; color:#e6edf3; white-space:nowrap; }
.p-hint { color:#718093; font-size:.7rem; white-space:nowrap; }
.empty { color:#718093; font-size:.78rem; padding:8px 2px; }
.grow { flex:1; }
.dbtn { background:#0f141f; border:1px solid #1e2634; color:#c6d0dc; font:inherit; font-size:11.5px;
  font-weight:620; padding:7px 13px; border-radius:9px; cursor:pointer;
  transition:background .13s, border-color .13s; display:inline-flex; align-items:center; gap:6px; }
.dbtn:hover { background:#1a2130; border-color:#313d51; }
.dbtn:active { transform:scale(.94); }
.dbtn.disc { color:#ff8f85; }
.dbtn.disc:hover { border-color:#4b2321; background:#1d1113; }
.dbtn:disabled { opacity:.4; cursor:default; pointer-events:none; }
.err { color:#ef6b62; font-size:.74rem; padding:0 14px 6px; }
.spark { width:110px; height:22px; color:var(--jb); flex-shrink:0; }
"#;

    format!(
        r#"{shell}<div id="dock">
  <div class="head">
    <span class="dot"></span>
    <span class="state" id="v-state">{state_label}</span>
    <span class="meta">{name}{sep}{kind}</span>
    <span class="grow"></span>
    <span class="stats">
      <svg id="v-spark" class="spark" viewBox="0 0 120 28" preserveAspectRatio="none" aria-hidden="true"></svg>
      <span><b id="v-ping">{ping}</b></span>
      <span><b id="v-speed">{speed}</b>/s</span>
      <span><b id="v-up">{up}</b></span>
    </span>
    <span class="btns">
      <button class="dbtn disc" data-cmd="vpndisconnect" id="disc" title="Disconnect"{disc_dis}>Disconnect</button>
      <button class="dbtn" data-cmd="vpnclose" id="x" title="Close panel">Close</button>
    </span>
  </div>
  <div class="err" id="v-err"{err_disp}>{err_html}</div>
  <div class="cont">
    {rows}
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
(function () {{
  // 1 Hz speed history -> a tiny sparkline (last 60 samples); kept on window
  // so re-rendering the dock does not wipe it
  var HIST = (window.__jarbDockHist = window.__jarbDockHist || []), MAXH = 60;
  var f = function (b) {{
    if (b < 1024) return b + ' B';
    if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
    return (b / 1048576).toFixed(2) + ' MB';
  }};
  function spark() {{
    var el = document.getElementById('v-spark');
    if (!el) return;
    if (!HIST.length) {{ el.innerHTML = ''; return; }}
    var max = 1;
    for (var i = 0; i < HIST.length; i++) if (HIST[i] > max) max = HIST[i];
    var pts = [];
    for (var j = 0; j < HIST.length; j++) {{
      var x = (MAXH > 1 ? j / (MAXH - 1) : 0) * 120;
      var y = 28 - (HIST[j] / max) * 26 - 1;
      pts.push(x.toFixed(1) + ',' + y.toFixed(1));
    }}
    el.innerHTML = '<polyline points="' + pts.join(' ') + '" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round"/>';
  }}
  window.VpnUI = {{
    push: function (st) {{
      if (!st) return;
      HIST.push(st.stats.speed || 0);
      if (HIST.length > MAXH) HIST.shift();
      spark();
      var set = function (id, v) {{
        var el = document.getElementById(id); if (el) el.textContent = v;
      }};
      // The state label, the dot and the Disconnect button are AUTHORITATIVE
      // here: a re-render only happens on a state change, and without this a
      // failed connect left the dock on "Connecting…" forever (the error text
      // and the red dot were unreachable).
      var LABELS = {{ connected: ['Connected', '#22c55e'], connecting: ['Connecting…', '#f59e0b'],
                     error: ['Error', '#ef4444'] }};
      var lbl = LABELS[st.state] || ['Off', '#9aa3b2'];
      set('v-state', lbl[0]);
      var dot = document.querySelector('#dock .head .dot');
      if (dot) dot.style.background = lbl[1];
      var disc = document.getElementById('disc');
      if (disc) disc.disabled = !(st.state === 'connected' || st.state === 'connecting');
      var err = document.getElementById('v-err');
      if (err) {{
        if (st.error) {{ err.textContent = st.error; err.style.display = ''; }}
        else {{ err.textContent = ''; err.style.display = 'none'; }}
      }}
      set('v-ping', st.stats.ping_ms ? st.stats.ping_ms + ' ms' : '—');
      set('v-speed', f(st.stats.speed));
      var s = st.stats.since_ms ? Math.floor((Date.now() - st.stats.since_ms) / 1000) : 0;
      set('v-up', s >= 3600 ? Math.floor(s / 3600) + 'h ' + Math.floor(s % 3600 / 60) + 'm'
        : s >= 60 ? Math.floor(s / 60) + 'm ' + (s % 60) + 's' : s + 's');
    }}
  }};
}})();
</script></body></html>"#,
        shell = ui::shell_dark(&format!("{} — VPN", app.name), accent, extra)
            .replace("VARSTATE", dot),
        state_label = state_label,
        name = ui::esc(&name),
        sep = if !name.is_empty() && !kind.is_empty() { " · " } else { "" },
        kind = ui::esc(&kind),
        err_html = ui::esc(error.as_deref().unwrap_or("")),
        err_disp = if error.is_some() { "" } else { r#" style="display:none""# },
        ping = ping,
        speed = speed,
        up = up,
        rows = rows,
        disc_dis = if st.as_ref().map(|s| s.state == "connected" || s.state == "connecting").unwrap_or(false) { "" } else { " disabled" },
        ident = ui::identity_js(app),
    )
}
