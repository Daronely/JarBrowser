//! The browser's VPN quick panel: pick a config, connect, see live stats.
//! Full management (add/delete configs, settings) lives in the LAUNCHER's
//! VPN section — the browser page stays quiet by design.

use crate as jbl;
use crate::ui;
use crate::vpn::VpnService;
use std::sync::Arc;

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
    let speed = crate::vpn::stats::speed_h(stats.speed);

    // config picker: one row per saved config, the active one highlighted
    let mut rows = String::new();
    for (key, raw) in &saved {
        let label = key.split(':').next().unwrap_or("config");
        let hint = crate::vpn::parse_config(raw)
            .map(|c| format!("{} · {}:{}", c.kind_str(), c.server, c.port))
            .unwrap_or_default();
        let on = st.as_ref().map(|s| s.name == label).unwrap_or(false);
        rows.push_str(&format!(
            r#"<button class="pick{on}" data-cmd="vpnconnectsaved" data-name="{l}">
  <span class="p-dot{on}"></span>
  <span class="p-name">{l}</span>
  <span class="p-hint">{h}</span>
  <span class="p-state">{s}</span>
</button>"#,
            on = if on { " on" } else { "" },
            l = ui::esc(label),
            h = ui::esc(&hint),
            s = if on { "connected" } else { "" },
        ));
    }
    if rows.is_empty() {
        rows = r#"<div class="empty">No configs yet — add one from the launcher's VPN section.</div>"#.into();
    }

    let extra = r#"
.vpn { max-width:640px; margin:0 auto; padding:34px 22px 60px; }
.vpn h1 { font-size:22px; margin:0 0 4px; }
.sub { color:var(--sub); font-size:.85rem; margin:0 0 22px; }
.status { border:2px solid #dbe0ea; border-radius:16px; padding:18px 20px; background:#fff;
  display:flex; align-items:center; gap:16px; box-shadow:0 6px 24px rgba(20,30,60,.06); }
.status .dot { width:13px; height:13px; border-radius:50%; background:VARSTATE; flex-shrink:0; }
.status h2 { font-size:17px; margin:0; }
.status .sub { color:var(--sub); font-size:.8rem; margin-top:2px; }
.status .grow { flex:1; }
.btn.disc { background:#fff; border:2px solid #e3e8f0; color:#b3423a; }
.btn.disc:hover { border-color:#b3423a; }
.statgrid { display:grid; grid-template-columns:repeat(auto-fit,minmax(130px,1fr)); gap:12px; margin:16px 0 4px; }
.stat { border:1px solid #e3e8f0; border-radius:12px; padding:12px 14px; background:#fafbfd; }
.stat .k { color:var(--sub); font-size:.7rem; text-transform:uppercase; letter-spacing:.06em; }
.stat .v { font-size:15px; font-weight:640; margin-top:3px; }
.err { color:#dc2626; font-size:.84rem; margin-top:10px; }
.sect { margin-top:24px; }
.sect h3 { font-size:13.5px; color:#47536b; margin:0 0 10px; }
.pick { display:flex; align-items:center; gap:11px; width:100%; text-align:left; font:inherit;
  padding:12px 15px; margin-bottom:8px; background:#fff; border:1.5px solid #e3e8f0; border-radius:13px;
  cursor:pointer; transition:border-color .13s, transform .1s; }
.pick:hover { border-color:var(--jb); transform:translateY(-1px); }
.pick.on { border-color:#1f4633; background:#f2faf5; }
.p-dot { width:9px; height:9px; border-radius:50%; background:#cfd6e2; flex-shrink:0; }
.p-dot.on { background:#22c55e; }
.p-name { font-weight:640; font-size:13.5px; }
.p-hint { color:var(--sub); font-size:.78rem; }
.p-state { margin-left:auto; color:#22c55e; font-size:.76rem; font-weight:660; }
.grow { flex:1; }
.empty { color:var(--sub); font-size:.86rem; padding:10px 2px; }
.note { color:#97a1b2; font-size:.78rem; margin-top:14px; line-height:1.5; }
"#;

    let err_html = error
        .map(|e| format!(r#"<div class="err">{}</div>"#, ui::esc(&e)))
        .unwrap_or_default();

    format!(
        r#"{shell}<div class="vpn">
  <h1>VPN</h1>
  <p class="sub">Quick connect — this jar's windows only. Manage configs in the launcher.</p>

  <div class="status">
    <span class="dot"></span>
    <div>
      <h2>{state_label}</h2>
      <div class="sub">{name}{sep}{kind}</div>
    </div>
    <span class="grow"></span>
    <button class="btn disc" data-cmd="vpndisconnect" id="disc">Disconnect</button>
  </div>
  {err_html}

  <div class="statgrid">
    <div class="stat"><div class="k">Ping</div><div class="v" id="v-ping">{ping}</div></div>
    <div class="stat"><div class="k">Speed</div><div class="v" id="v-speed">{speed}</div></div>
    <div class="stat"><div class="k">Uptime</div><div class="v" id="v-up">{up}</div></div>
  </div>

  <div class="sect">
    <h3>Configs</h3>
    {rows}
  </div>

  <p class="note">The tunnel runs inside JarBrowser (userspace, no admin rights). Only this
  browser's traffic is routed; the rest of your system stays direct.</p>
</div>
<script>
{ident}
JarBrowser.bind(document);
(function () {{
  window.VpnUI = {{
    push: function (st) {{
      if (!st) return;
      var set = function (id, v) {{
        var el = document.getElementById(id); if (el) el.textContent = v;
      }};
      var f = function (b) {{
        if (b < 1024) return b + ' B';
        if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
        return (b / 1048576).toFixed(2) + ' MB';
      }};
      set('v-ping', st.stats.ping_ms ? st.stats.ping_ms + ' ms' : '—');
      set('v-speed', f(st.stats.speed) + '/s');
      var s = st.stats.since_ms ? Math.floor((Date.now() - st.stats.since_ms) / 1000) : 0;
      set('v-up', s >= 3600 ? Math.floor(s / 3600) + 'h ' + Math.floor(s % 3600 / 60) + 'm'
        : s >= 60 ? Math.floor(s / 60) + 'm ' + (s % 60) + 's' : s + 's');
    }}
  }};
}})();
</script></body></html>"#,
        shell = ui::shell(&format!("{} — VPN", ui::esc(&app.name)), accent, extra)
            .replace("VARSTATE", dot),
        state_label = state_label,
        name = ui::esc(&name),
        sep = if !name.is_empty() && !kind.is_empty() { " · " } else { "" },
        kind = ui::esc(&kind),
        err_html = err_html,
        ping = ping,
        speed = speed,
        up = up,
        rows = rows,
        ident = ui::identity_js(app),
    )
}
