//! The launcher's Settings section: browsers folder, downloads folder,
//! search engine default and a few launcher behaviors (dark theme).

use crate as jbl;
use crate::ui;

pub fn launcher_settings_page(app: &jbl::App) -> String {
    let accent = jbl::color_hex(app.color);
    let s = app.settings();
    let engines = jbl::ENGINES;
    let n = jbl::list_instances(app)
        .into_iter()
        .filter(|i| !i.name.eq_ignore_ascii_case(&app.name))
        .count();
    let downloads = s.downloads_dir.trim();
    let downloads_show = if downloads.is_empty() {
        jbl::default_downloads_dir().to_string_lossy().to_string()
    } else {
        downloads.to_string()
    };

    // engine chips: per-launcher default; each jar overrides in its own settings
    let mut chips = String::new();
    for (id, label, _url) in engines.iter() {
        let cur = app.engine();
        let on = cur == *id;
        chips.push_str(&format!(
            r#"<button class="chip{on}" data-cmd="setengine" data-engine="{id}">{label}</button>"#,
            on = if on { " on" } else { "" },
            id = id,
            label = label,
        ));
    }

    let extra = r#"
.setwrap { max-width:860px; margin:0 auto; padding:6px 10px 60px; }
.setwrap h1 { font-size:23px; margin:0 0 4px; }
.lead { color:#7c8899; font-size:.86rem; margin:0 0 26px; }
.card { border:1px solid #1d2431; border-radius:18px; padding:20px 22px; background:#11161f;
  margin-bottom:18px; }
.card h3 { font-size:14.5px; color:#e6edf3; margin:0 0 6px; }
.card .desc { color:#7c8899; font-size:.82rem; margin:0 0 14px; line-height:1.5; }
.pathbox { display:flex; gap:8px; align-items:center; }
.pathbox code { flex:1; display:block; padding:10px 13px; background:#12161f; color:#c6d0dc;
  border:1px solid #202836; border-radius:11px; font-size:12.5px; overflow:hidden;
  text-overflow:ellipsis; white-space:nowrap; }
.btn.small { padding:7px 14px; font-size:12.5px; border-radius:10px; background:#131924; color:#c6d0dc;
  border:1px solid #262f3e; display:inline-flex; align-items:center; gap:7px; }
.btn.small:hover { border-color:#3a4658; color:#f4f7fb; }
.btn.small.save { background:VARACC; color:VARON; border:none; font-weight:700; }
input.dir { width:100%; font:inherit; font-size:13px; padding:11px 14px; color:#e6edf3;
  background:#12161f; border:1.5px solid #202836; border-radius:12px; outline:none; }
input.dir:focus { border-color:VARACC; }
input.dir::placeholder { color:#566070; }
.chips { display:flex; gap:9px; flex-wrap:wrap; }
.chip { padding:8px 16px; border-radius:999px; background:#131924; border:1px solid #262f3e;
  color:#8b98ab; font:inherit; font-size:13px; cursor:pointer; }
.chip:hover { border-color:#3a4658; color:#c6d0dc; }
.chip.on { background:VARACC; border-color:transparent; color:VARON; font-weight:700; }
.hint { color:#5d6980; font-size:.78rem; margin-top:10px; }
.row { display:flex; gap:10px; align-items:center; flex-wrap:wrap; margin-top:12px; }
.data { color:#5d6980; font-size:.8rem; margin-top:6px; }
.data b { color:#8b98ab; }
"#;

    format!(
        r#"{shell}<div class="setwrap">
  <h1>Settings</h1>
  <p class="lead">Launcher-wide preferences — shared by every jar of this installation.</p>

  <div class="card">
    <h3>Browsers folder</h3>
    <div class="desc">Where jars live. New jars are created here.</div>
    <div class="pathbox">
      <code id="bdir" title="{bdir}">{bdir}</code>
      <button class="btn small" data-cmd="openbrowsers">Open folder</button>
      <button class="btn small" data-cmd="copybrowsers">Copy path</button>
    </div>
    <div class="hint">{jars_note}</div>
  </div>

  <div class="card">
    <h3>Downloads folder</h3>
    <div class="desc">Where browser windows save downloads. Leave empty for the system default.</div>
    <div class="pathbox">
      <code id="ddir" title="{ddir}">{ddir}</code>
      <button class="btn small" data-cmd="opendownloads">Open folder</button>
    </div>
    <div class="row">
      <input class="dir" id="ndir" placeholder="Custom downloads folder (full path)" value="{downloads_val}" aria-label="Custom downloads folder"/>
      <button class="btn small save" id="ndir-save">Save</button>
      <button class="btn small" id="ndir-clear">Use system default</button>
    </div>
    <div class="hint">Applied to new tabs immediately; each jar saves into the same folder.</div>
  </div>

  {net_card}

  <div class="card">
    <h3>Search engine</h3>
    <div class="desc">The default engine for searches typed into the address bar (each jar can pick its own).</div>
    <div class="chips">{chips}</div>
  </div>

  <div class="card">
    <h3>About</h3>
    <div class="data">JarBrowser <b>{ver}</b> · launcher + tabbed multi-profile browser + userspace VPN.<br/>
    Data root: <b>{root}</b> · {n} jar{npl} installed · passwords vault: {vault}.</div>
  </div>
</div>
<script>
{ident}
JarBrowser.bind(document);
// The generic data-cmd binder only forwards data-* attributes, so the old
// Save button sent `savedownloads` with NO dir — which RESET the setting to
// the OS default while toasting "Downloads folder saved".
(function () {{
  var input = document.getElementById('ndir');
  function save(v) {{ JarBrowser.send({{ cmd: 'savedownloads', dir: v }}); }}
  var b = document.getElementById('ndir-save');
  if (b) b.addEventListener('click', function (e) {{
    e.stopImmediatePropagation();
    save((input && input.value || '').trim());
  }});
  var c = document.getElementById('ndir-clear');
  if (c) c.addEventListener('click', function (e) {{
    e.stopImmediatePropagation();
    if (input) input.value = '';
    save('');
  }});
  if (input) input.addEventListener('keydown', function (e) {{
    if (e.key === 'Enter') {{ e.preventDefault(); save((input.value || '').trim()); }}
  }});
}})();
</script></body></html>"#,
        shell = ui::shell_dark("Settings — JarBrowser", accent, extra)
            .replace("VARON", ui::on_accent(accent))
            .replace("VARACC", accent),
        bdir = ui::esc(&app.jars_dir.to_string_lossy()),
        jars_note = if app.jars_is_fallback {
            "This folder is read-only for your user (a system-wide install), so jars live in the data root instead — everything still works."
                .to_string()
        } else {
            "To move the whole installation: quit JarBrowser, move the folder (with every jar exe in it), launch JarBrowser from the new location — jars re-appear automatically.".to_string()
        },
        ddir = ui::esc(&downloads_show),
        downloads_val = ui::esc(downloads),
        chips = chips,
        net_card = ui::net_mode_card(app),
        root = ui::esc(&app.root.to_string_lossy()),
        n = n,
        npl = if n == 1 { "" } else { "s" },
        ver = env!("CARGO_PKG_VERSION"),
        vault = if cfg!(target_os = "windows") { "DPAPI" } else { "AES-256-GCM" },
        ident = ui::identity_js(app),
    )
}
