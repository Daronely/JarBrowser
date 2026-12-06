//! The launcher's VPN section: the FULL manager (dark theme, like the cellar).
//! Add / delete configs, connect / disconnect, live stats, auto-connect.
//! The browser windows get a minimal quick panel instead (vpn_page.rs).

use crate as jbl;
use crate::ui;
use crate::vpn::VpnService;
use std::sync::Arc;

/// The parsed facts about a saved config, as a `<dl>` for the row's Details
/// disclosure (server / transport / TLS / auth — everything you need to tell
/// two servers with the same display name apart).
fn config_details(c: &crate::vpn::Config) -> String {
    use crate::vpn::config::Transport;
    let mut out = String::new();
    let mut row = |k: &str, v: String| {
        out.push_str(&format!("<dt>{}</dt><dd>{}</dd>", k, ui::esc(&v)));
    };
    row("Type", c.kind_str().to_string());
    row("Server", format!("{}:{}", c.server, c.port));
    match &c.transport {
        Transport::Tcp => row("Transport", "tcp".into()),
        Transport::Ws { path, host } => row("Transport", format!("websocket · {} · host {}", path, host)),
    }
    match &c.tls {
        Some(t) => row(
            "TLS",
            format!("sni {}{}", t.sni, if t.insecure { " · INSECURE (no cert check)" } else { "" }),
        ),
        None => row("TLS", "none (plaintext)".into()),
    }
    if !c.uuid.is_empty() {
        let u = &c.uuid;
        let masked = if u.len() > 8 {
            format!("{}…{}", &u[..4], &u[u.len() - 4..])
        } else {
            u.clone()
        };
        row("UUID", masked);
    }
    if !c.password.is_empty() {
        row("Password", "•".repeat(8));
    }
    if !c.user.is_empty() {
        row("User", c.user.clone());
    }
    if let Some(wg) = &c.wg {
        row("Tunnel address", wg.address.to_string());
        row("Endpoint", wg.endpoint.to_string());
        row("Keepalive", format!("{}s", wg.keepalive));
    }
    out
}

pub fn launcher_vpn_page(app: &jbl::App, vpn: &Arc<VpnService>) -> String {
    let accent = jbl::color_hex(app.color);
    let st = vpn.current().map(|h| h.status());
    let saved = vpn.configs();
    let auto = app.settings().vpn_auto_connect;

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

    // ---- saved config rows ---- (addressed by full key, labelled from the
    // parsed config: names with ':' used to be truncated and two servers
    // sharing a name were indistinguishable)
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
        let connected = st.as_ref().map(|s| s.key == *key).unwrap_or(false);
        let details = parsed
            .as_ref()
            .map(config_details)
            .unwrap_or_else(|| "<dt>Config</dt><dd>could not be parsed</dd>".to_string());
        rows.push_str(&format!(
            r#"<div class="cfg{on}">
  <div class="cfg-row">
    <span class="cfg-dot{on}"></span>
    <span class="cfg-name">{l}</span>
    <span class="cfg-hint">{h}</span>
    <span class="grow"></span>
    <button class="btn small {primary}" data-cmd="vpnconnectsaved" data-key="{k}">{clabel}</button>
    <button class="btn small ghost" data-cmd="vpndelete" data-key="{k}">Delete</button>
  </div>
  <details class="cfg-det">
    <summary>Details</summary>
    <dl>{details}</dl>
    <button class="btn small ghost" data-cmd="copytext" data-text="{raw}">Copy link</button>
  </details>
</div>"#,
            on = if connected { " on" } else { "" },
            primary = if connected { "" } else { " primary" },
            clabel = if connected { "Connected" } else { "Connect" },
            k = ui::esc(key),
            l = ui::esc(&label),
            h = ui::esc(&hint),
            details = details,
            raw = ui::esc(raw),
        ));
    }
    if rows.is_empty() {
        rows = r#"<div class="empty">No saved configs yet — paste one below.</div>"#.into();
    }

    let extra = r#"
.vpnwrap { max-width:860px; margin:0 auto; padding:6px 10px 60px; }
.vpnwrap h1 { font-size:23px; margin:0 0 4px; }
.lead { color:#7c8899; font-size:.86rem; margin:0 0 26px; }
.status { border:1px solid #1d2431; border-radius:18px; padding:20px 22px; background:#11161f;
  display:flex; align-items:center; gap:18px; }
.status .dot { width:14px; height:14px; border-radius:50%; background:VARSTATE; flex-shrink:0; }
.status h2 { font-size:18px; margin:0; }
.status .sub { color:#7c8899; font-size:.84rem; margin-top:2px; }
.status .grow { flex:1; }
.btn.disc { background:#2a1215; border:1px solid #5b2a28; color:#f0b4b0; }
.btn.disc:hover { border-color:#7a3530; }
.btn.disc:disabled { opacity:.4; cursor:default; pointer-events:none; }
.statgrid { display:grid; grid-template-columns:repeat(auto-fit,minmax(140px,1fr)); gap:12px; margin:18px 0 4px; }
.stat { border:1px solid #1d2431; border-radius:14px; padding:13px 15px; background:#11161f; }
.stat .k { color:#5d6980; font-size:.7rem; text-transform:uppercase; letter-spacing:.07em; }
.stat .v { font-size:16px; font-weight:660; margin-top:4px; }
.err { color:#ef6b62; font-size:.84rem; margin-top:12px; }
.sect { margin-top:30px; }
.sect h3 { font-size:14px; color:#c6d0dc; margin:0 0 12px; }
textarea { width:100%; height:120px; font:inherit; font-size:13px; padding:13px 15px; color:#e6edf3;
  background:#12161f; border:1.5px solid #202836; border-radius:13px; outline:none; resize:vertical; }
textarea:focus { border-color:VARACC; }
textarea::placeholder { color:#566070; }
.row { display:flex; gap:10px; margin-top:12px; align-items:center; flex-wrap:wrap; }
.hint { color:#5d6980; font-size:.78rem; }
#suburl { width:100%; font:inherit; font-size:13px; padding:12px 15px; color:#e6edf3;
  background:#12161f; border:1.5px solid #202836; border-radius:13px; outline:none;
  transition:border-color .15s, box-shadow .15s; }
#suburl:focus { border-color:VARACC; box-shadow:0 0 0 4px rgba(127,127,127,.06); }
#suburl::placeholder { color:#566070; }
#subgo.busy { opacity:.65; pointer-events:none; }
.cfg { border:1px solid #1d2431; border-radius:14px; padding:12px 15px; margin-bottom:9px; background:#11161f;
  transition:border-color .15s; }
.cfg:hover { border-color:#2c3546; }
.cfg.on { border-color:#1f4633; background:#0f1815; }
.cfg-row { display:flex; align-items:center; gap:11px; flex-wrap:wrap; }
.cfg-dot { width:8px; height:8px; border-radius:50%; background:#2c3546; flex-shrink:0; }
.cfg-dot.on { background:#22c55e; box-shadow:0 0 8px rgba(34,197,94,.5); }
.cfg-name { font-weight:650; font-size:13.5px; color:#e6edf3; }
.cfg-hint { color:#5d6980; font-size:.78rem; }
.grow { flex:1; }
.btn.small { padding:7px 14px; font-size:12.5px; border-radius:10px; background:#131924; color:#c6d0dc;
  border:1px solid #262f3e; }
.btn.small:hover { border-color:#3a4658; color:#f4f7fb; }
.btn.small.primary { background:VARACC; color:VARON; border:none; font-weight:700; }
.btn.small.ghost { color:#8b98ab; }
.empty { color:#5d6980; font-size:.86rem; padding:12px 2px; }
.auto { display:flex; align-items:center; gap:10px; margin-top:12px; color:#8b98ab; font-size:.84rem;
  cursor:pointer; user-select:none; }
.auto input { accent-color:VARACC; width:16px; height:16px; cursor:pointer; }
.note { color:#5d6980; font-size:.78rem; margin-top:18px; line-height:1.55; }
.cfg-det { margin-top:10px; }
.cfg-det summary { cursor:pointer; color:#5d6980; font-size:.76rem; list-style:none; display:inline-flex; align-items:center; gap:6px; }
.cfg-det summary::-webkit-details-marker { display:none; }
.cfg-det summary::before { content:'▸'; font-size:.7rem; transition:transform .15s; }
.cfg-det[open] summary::before { transform:rotate(90deg); }
.cfg-det summary:hover { color:#c6d0dc; }
.cfg-det dl { display:grid; grid-template-columns:auto 1fr; gap:4px 14px; margin:10px 0 12px; font-size:.8rem; }
.cfg-det dt { color:#5d6980; }
.cfg-det dd { margin:0; color:#c6d0dc; overflow-wrap:anywhere; }
.spark { width:100%; height:28px; color:VARACC; display:block; }
.peak { display:block; margin-top:4px; font-size:.68rem; color:#5d6980; font-weight:500; }
"#;

    format!(
        r#"{shell}<div class="vpnwrap">
  <h1>VPN</h1>
  <p class="lead">Installation-wide tunnel — WireGuard, VLESS, Trojan, VMess or SOCKS5.
  Only JarBrowser windows are routed; the rest of your system stays direct.</p>

  <div class="status">
    <span class="dot"></span>
    <div>
      <h2 id="v-state">{state_label}</h2>
      <div class="sub">{name}{sep}{kind}</div>
    </div>
    <span class="grow"></span>
    <button class="btn disc" data-cmd="vpndisconnect" id="disc"{disc_dis}>Disconnect</button>
  </div>
  <div class="err" id="v-err"{err_disp}>{err_html}</div>

  <div class="statgrid">
    <div class="stat"><div class="k">Ping</div><div class="v" id="v-ping">{ping}</div></div>
    <div class="stat"><div class="k">Speed</div><div class="v" id="v-speed">{speed}</div></div>
    <div class="stat"><div class="k">Uptime</div><div class="v" id="v-up">{up}</div></div>
    <div class="stat"><div class="k">Sent</div><div class="v" id="v-tx">{tx}</div></div>
    <div class="stat"><div class="k">Received</div><div class="v" id="v-rx">{rx}</div></div>
    <div class="stat"><div class="k">Traffic</div><div class="v">
      <svg id="v-spark" class="spark" viewBox="0 0 120 28" preserveAspectRatio="none" aria-hidden="true"></svg>
      <span class="peak" id="v-peak">—</span>
    </div></div>
  </div>

  <div class="sect">
    <h3>Add a config</h3>
    <textarea id="raw" placeholder="Paste a WireGuard .conf, or a vless:// trojan:// vmess:// socks5:// link…"></textarea>
    <div class="row">
      <button class="btn small primary" data-cmd="vpnconnect" id="go">Connect &amp; save</button>
      <span class="hint">accepted: WireGuard conf · vless:// · trojan:// · vmess:// (tcp+ws) · socks5:// · Ctrl+Enter to connect</span>
    </div>
    <label class="auto"><input type="checkbox" id="autoconn" {chk}/>
      Auto-connect my last-used config whenever JarBrowser starts</label>
  </div>

  <div class="sect">
    <h3>Subscription</h3>
    <input id="suburl" type="text" spellcheck="false" autocomplete="off"
      placeholder="https://provider.example/sub/…" value="{suburl}"/>
    <div class="row">
      <button class="btn small primary" id="subgo" data-cmd="vpnsub">{idownload} Import &amp; save</button>
      <span class="hint">fetches the sub and adds every parsable config — re-import refreshes in place (dedupe by name·server·port). When the VPN is up, the sub is fetched through the tunnel.</span>
    </div>
    <div id="substat" class="hint" style="margin-top:8px"></div>
  </div>

  <div class="sect">
    <h3>Saved configs</h3>
    {rows}
  </div>

  <p class="note">The tunnel runs inside JarBrowser (userspace) — no admin rights, no system VPN.
  Configs are shared by every jar; each jar's browser window has a quick connect panel.</p>
</div>
<script>
{ident}
JarBrowser.bind(document);
(function () {{
  var el = function (i) {{ return document.getElementById(i); }};
  // "Connect & save" must carry the textarea's text: the generic data-cmd
  // binder only sends data-* attributes, so without this handler `raw` was
  // always missing and every connect died with "Paste a config first".
  if (el('go')) el('go').addEventListener('click', function (e) {{
    e.stopImmediatePropagation();
    var raw = (el('raw') && el('raw').value) || '';
    if (!raw.trim()) {{ JarBrowser.toast('Paste a config first', false); return; }}
    JarBrowser.send({{ cmd: 'vpnconnect', raw: raw }});
  }});
  if (el('subgo')) el('subgo').addEventListener('click', function (e) {{
    e.stopImmediatePropagation();
    var u = (el('suburl') && el('suburl').value || '').trim();
    if (!/^https?:\/\//i.test(u)) {{
      JarBrowser.toast('Paste a subscription URL (http/https)', false);
      return;
    }}
    var b = el('subgo');
    b.classList.add('busy');
    b.dataset.old = b.innerHTML;
    b.innerHTML = 'Fetching…';
    JarBrowser.send({{ cmd: 'vpnsub', url: u }});
  }});
  if (el('suburl')) el('suburl').addEventListener('keydown', function (e) {{
    if (e.key === 'Enter') {{ e.preventDefault(); if (el('subgo')) el('subgo').click(); }}
  }});
  // Rust reports the import result here (refresh_launcher_vpn re-renders
  // the whole section, so this only matters for the in-place flash)
  window.SubDone = function (msg, ok) {{
    var st = el('substat');
    if (st) {{ st.textContent = msg; st.style.color = ok ? '#7ddc9a' : '#ef6b62'; }}
    var b = el('subgo');
    if (b && b.classList.contains('busy')) {{ b.classList.remove('busy'); b.innerHTML = b.dataset.old || 'Import & save'; }}
  }};
  if (el('raw')) el('raw').addEventListener('keydown', function (e) {{
    // Ctrl/Cmd+Enter in the textarea = Connect & save
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {{
      e.preventDefault();
      if (el('go')) el('go').click();
    }}
  }});
  if (el('autoconn')) el('autoconn').addEventListener('change', function () {{
    JarBrowser.send({{ cmd: 'vpnauto', on: el('autoconn').checked }});
  }});
  // 1 Hz speed history -> a tiny sparkline (last 60 samples). Kept on
  // `window` so a section re-injection (every VPN state change) does not wipe
  // the line the user is watching.
  var HIST = (window.__jarbVpnHist = window.__jarbVpnHist || []), MAXH = 60;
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
    var pk = document.getElementById('v-peak');
    if (pk) pk.textContent = 'peak ' + f(max) + '/s';
  }}
  var f = function (b) {{
    if (b < 1024) return b + ' B';
    if (b < 1048576) return (b / 1024).toFixed(1) + ' KB';
    return (b / 1048576).toFixed(2) + ' MB';
  }};
  window.VpnUI = {{
    push: function (st) {{
      if (!st) return;
      HIST.push(st.stats.speed || 0);
      if (HIST.length > MAXH) HIST.shift();
      spark();
      var set = function (id, v) {{ var e = el(id); if (e) e.textContent = v; }};
      // authoritative state: the section only re-renders on a state change,
      // and a failed connect used to leave it on "Connecting…" forever
      var LABELS = {{ connected: ['Connected', '#22c55e'], connecting: ['Connecting…', '#f59e0b'],
                     error: ['Error', '#ef4444'] }};
      var lbl = LABELS[st.state] || ['Off', '#9aa3b2'];
      set('v-state', lbl[0]);
      var dot = document.querySelector('.status .dot');
      if (dot) dot.style.background = lbl[1];
      var disc = document.getElementById('disc');
      if (disc) disc.disabled = !(st.state === 'connected' || st.state === 'connecting');
      var err = document.getElementById('v-err');
      if (err) {{
        if (st.error) {{ err.textContent = st.error; err.style.display = ''; }}
        else {{ err.textContent = ''; err.style.display = 'none'; }}
      }}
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
        shell = ui::shell_dark("VPN — JarBrowser", accent, extra)
            .replace("VARSTATE", dot)
            .replace("VARON", ui::on_accent(accent))
            .replace("VARACC", accent),
        state_label = state_label,
        name = ui::esc(&name),
        sep = if !name.is_empty() && !kind.is_empty() { " · " } else { "" },
        kind = ui::esc(&kind),
        err_html = ui::esc(error.as_deref().unwrap_or("")),
        err_disp = if error.is_some() { "" } else { r#" style="display:none""# },
        ping = ping,
        speed = speed,
        up = up,
        tx = tx,
        rx = rx,
        chk = if auto { "checked" } else { "" },
        suburl = ui::esc(&app.settings().vpn_sub_url),
        idownload = ui::icon("download", 13),
        disc_dis = if st.as_ref().map(|s| s.state == "connected" || s.state == "connecting").unwrap_or(false) { "" } else { " disabled" },
        rows = rows,
        ident = ui::identity_js(app),
    )
}
