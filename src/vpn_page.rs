//! The VPN tab: connect / disconnect, saved configs, live stats.
//! This is internal-page UI (light theme like the other internal pages).

use crate as jbl;
use crate::ui;
use crate::vpn::VpnService;
use std::sync::Arc;

/// HTML for the VPN page. `vpn` gives the current status + saved configs.
pub fn vpn_page(app: &jbl::App, vpn: &Arc<VpnService>) -> String {
    let accent = crate::color_hex(app.color);
    let st = vpn.current().map(|h| h.status());
    let saved = vpn.configs();

    // ---- status card ----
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
    let tx = crate::vpn::stats::bytes_h(stats.tx);
    let rx = crate::vpn::stats::bytes_h(stats.rx);

    // ---- saved config chips ----
    let mut chips = String::new();
    for (key, raw) in &saved {
        let label = key.split(':').next().unwrap_or("config");
        let hint = crate::vpn::parse_config(raw)
            .map(|c| format!("{} · {}:{}", c.kind_str(), c.server, c.port))
            .unwrap_or_default();
        chips.push_str(&format!(
            r#"<div class="cfg" data-name="{l}">
  <div class="cfg-row">
    <span class="cfg-name">{l}</span>
    <span class="cfg-hint">{h}</span>
    <span class="grow"></span>
    <button class="btn small" data-cmd="vpnconnectsaved" data-name="{l}">Connect</button>
    <button class="btn small ghost" data-cmd="vpndelete" data-name="{l}">×</button>
  </div>
</div>"#,
            l = ui::esc(label),
            h = ui::esc(&hint),
        ));
    }
    if chips.is_empty() {
        chips = r#"<div class="empty">No saved configs yet — paste one below.</div>"#.into();
    }

    let extra = r#"
.vpn { max-width:760px; margin:0 auto; padding:34px 22px 60px; }
.status { border:2px solid #dbe0ea; border-radius:16px; padding:20px 22px; background:#fff;
  display:flex; align-items:center; gap:18px; box-shadow:0 6px 24px rgba(20,30,60,.06); }
.status .dot { width:14px; height:14px; border-radius:50%; background:VARSTATE; }
.status h2 { font-size:18px; margin:0; }
.status .sub { color:var(--sub); font-size:.84rem; margin-top:2px; }
.status .grow { flex:1; }
.statgrid { display:grid; grid-template-columns:repeat(auto-fit,minmax(130px,1fr)); gap:12px;
  margin:18px 0 6px; }
.stat { border:1px solid #e3e8f0; border-radius:12px; padding:12px 14px; background:#fafbfd; }
.stat .k { color:var(--sub); font-size:.72rem; text-transform:uppercase; letter-spacing:.06em; }
.stat .v { font-size:15px; font-weight:640; margin-top:3px; }
.err { color:#dc2626; font-size:.84rem; margin-top:10px; }
.sect { margin-top:26px; }
.sect h3 { font-size:14px; color:#47536b; margin:0 0 10px; }
textarea { width:100%; height:110px; font:inherit; font-size:13px; padding:12px 14px;
  border:2px solid #dbe0ea; border-radius:12px; outline:none; resize:vertical; }
textarea:focus { border-color:var(--jb); }
.row { display:flex; gap:10px; margin-top:10px; align-items:center; }
.cfg { border:1px solid #e3e8f0; border-radius:12px; padding:10px 14px; margin-bottom:8px; background:#fff; }
.cfg-row { display:flex; align-items:center; gap:10px; }
.cfg-name { font-weight:640; font-size:13.5px; }
.cfg-hint { color:var(--sub); font-size:.78rem; }
.grow { flex:1; }
.empty { color:var(--sub); font-size:.86rem; padding:10px 2px; }
.note { color:#97a1b2; font-size:.78rem; margin-top:14px; line-height:1.5; }
"#;

    let err_html = error
        .map(|e| format!(r#"<div class="err">{}</div>"#, ui::esc(&e)))
        .unwrap_or_default();

    format!(
        r#"{shell}<div class="vpn">
  <h1 style="font-size:24px;margin:0 0 4px;">VPN</h1>
  <p class="sub" style="color:var(--sub);margin:0 0 22px;">
    Route this jar's browsing through a tunnel — WireGuard, VLESS, Trojan, VMess or SOCKS5.
    Only JarBrowser windows use it; the rest of your system stays direct.
  </p>

  <div class="status">
    <span class="dot"></span>
    <div>
      <h2>{state_label}</h2>
      <div class="sub">{name}{sep}{kind}</div>
    </div>
    <span class="grow"></span>
    <button class="btn" data-cmd="vpndisconnect" id="disc">Disconnect</button>
  </div>
  {err_html}

  <div class="statgrid">
    <div class="stat"><div class="k">Ping</div><div class="v" id="v-ping">{ping}</div></div>
    <div class="stat"><div class="k">Speed</div><div class="v" id="v-speed">{speed}</div></div>
    <div class="stat"><div class="k">Uptime</div><div class="v" id="v-up">{up}</div></div>
    <div class="stat"><div class="k">Sent</div><div class="v" id="v-tx">{tx}</div></div>
    <div class="stat"><div class="k">Received</div><div class="v" id="v-rx">{rx}</div></div>
  </div>

  <div class="sect">
    <h3>Add a config</h3>
    <textarea id="raw" placeholder="Paste a WireGuard .conf, or a vless:// trojan:// vmess:// socks5:// link…"></textarea>
    <div class="row">
      <button class="btn save" data-cmd="vpnconnect" id="go">Connect &amp; save</button>
      <span class="hint" style="color:var(--sub);font-size:.8rem;">accepted: WireGuard conf · vless:// · trojan:// · vmess:// (tcp) · socks5://</span>
    </div>
  </div>

  <div class="sect">
    <h3>Saved configs</h3>
    {chips}
  </div>

  <p class="note">The tunnel runs inside JarBrowser (userspace) — no admin rights, no system
  VPN. Traffic of <b>this browser's windows only</b> is routed; disconnect to go direct again.</p>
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
      set('v-tx', f(st.stats.tx));
      set('v-rx', f(st.stats.rx));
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
        tx = tx,
        rx = rx,
        chips = chips,
        ident = ui::identity_js(app),
    )
}
