#!/usr/bin/env python3
"""Generate self-contained preview.html + panel.html (Three.js MIT inlined, offline)."""
import pathlib
here = pathlib.Path(__file__).parent
three = (here / "three.module.min.js").read_text()
vex = (here / "vex.js").read_text()
forma = (here / "forma/parts.json").read_text()
import base64
model_b64 = base64.b64encode((here / "generated/vex-generated.glb").read_bytes()).decode()
assert "</script" not in three and "</script" not in vex

BOOT = """
<script>__VEX__</script>
<script id="three-src" type="text/plain">__THREE__</script>
<script type="module">
  const src = document.getElementById("three-src").textContent;
  const THREE = await import(URL.createObjectURL(new Blob([src], {type:"text/javascript"})));
  const vex = window.initVex(THREE, document.getElementById("stage"), {});
  window.vex = vex;
  window.vexSetState = (s, t) => vex.setState(s, t || "");
  window.vexSay = (t) => vex.say(t);
  window.vexReduced = (v) => vex.setReducedMotion(!!v);
  window.vexEmote = (n) => vex.emote(n);
  window.vexSkin = (n) => vex.setSkin(n);
  window.vexHistory = () => vex.getHistory();
  const q = new URLSearchParams(location.search);
  const lines = {idle:"I am Vex. Command me.",listening:"Speak. I am listening, mortal.",
    thinking:"Hmm. Even demons must think.",speaking:"Your PC is mine now. Kidding. Mostly.",
    tool:"Working. Watch and learn.",approval:"Approve this exact action?",
    error:"Something broke. Not my fault.",pilot:"Pilot mode. I take the mouse."};
  window.__vexLines = lines;
  if (q.get("state")) vex.setState(q.get("state"), lines[q.get("state")] || "");
  else if (!window.__vexPanel) vex.say(lines.idle, 5000);
  if (q.get("reduced")) vex.setReducedMotion(true);
  if (q.get("skin")) vex.setSkin(q.get("skin"));
  if (q.get("emote")) setTimeout(() => vex.emote(q.get("emote")), 500);
  document.dispatchEvent(new Event("vex-ready"));
</script>"""

PREVIEW = """<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Vex — Roventis Agent character</title>
<style>
  *{box-sizing:border-box} body{margin:0;min-height:100vh;display:grid;place-items:center;
    background:radial-gradient(900px 600px at 50% 30%,#5b3a75 0%,#2c1a44 55%,#150c26 100%);
    color:#f5eeff;font-family:system-ui,sans-serif}
  .wrap{text-align:center;padding:24px}
  h1{margin:0;font-size:30px;letter-spacing:.14em} h1 b{color:#ff5c6c}
  p{color:#b8a9cc;margin:6px 0 16px}
  #stage{width:min(520px,94vw);height:min(660px,76vh);margin:0 auto;position:relative;
    border:1px solid rgba(255,92,108,.35);border-radius:24px;overflow:hidden;
    background:radial-gradient(460px 460px at 50% 42%,rgba(255,120,140,.30),rgba(180,140,255,.28) 55%,rgba(70,45,110,.55));
    box-shadow:0 24px 70px rgba(0,0,0,.6),inset 0 1px 0 rgba(255,255,255,.08)}
  .row{display:flex;flex-wrap:wrap;gap:8px;justify-content:center;margin-top:16px;max-width:640px}
  button{background:rgba(255,255,255,.06);color:#f5eeff;border:1px solid rgba(255,255,255,.16);
    padding:8px 14px;border-radius:999px;cursor:pointer;font-weight:600}
  button:hover{border-color:#ff5c6c;color:#ff8f9c} button.on{background:#ff2a3c;border-color:#ff2a3c;color:#fff}
  .lbl{width:100%;font-size:11px;letter-spacing:.12em;text-transform:uppercase;color:#9d8ab8;margin-top:6px}
  .note{font-size:12px;color:#9d8ab8;max-width:640px;margin:14px auto 0}
  .sw{display:inline-block;width:10px;height:10px;border-radius:50%;margin-right:7px;vertical-align:-1px}
</style></head><body>
<div class="wrap">
  <h1><b>VEX</b> · ROVENTIS AGENT</h1>
  <p>Generated detailed demon (Hunyuan3D-2 on Kaggle 2xT4). Move your mouse — he watches. Click him — he listens.</p>
  <div id="stage"></div>
  <div class="row" id="states"></div>
  <div class="row" id="skins"></div>
  <div class="row" id="emotes"></div>
  <p class="note">Skins are colour tints on the same outfit geometry (not new outfits).
  The generated model is static/unrigged, so emotes are whole-body motion + aura/light colour — no lip-sync.
  Speech history is listed inside the stage (bottom-left).</p>
</div>
__BOOT__
<script>
  document.addEventListener("vex-ready", () => {
    const row = document.getElementById("states");
    const tb = document.createElement("button"); tb.textContent = "model: generated";
    tb.onclick = () => { const m = window.vex.getModel() === "generated" ? "procedural" : "generated";
      tb.textContent = "model: " + window.vex.setModel(m); };
    row.appendChild(tb);
    Object.keys(window.__vexLines).forEach((s, i) => {
      const b = document.createElement("button"); b.textContent = s; if (!i) b.className = "on";
      b.onclick = () => { row.querySelectorAll("button").forEach(x => x.classList.remove("on"));
        b.classList.add("on"); window.vex.setState(s, window.__vexLines[s]); };
      row.appendChild(b);
    });
    const skinRow = document.getElementById("skins");
    const sl = document.createElement("div"); sl.className = "lbl";
    sl.textContent = "Skin tint — same outfit, new colour"; skinRow.appendChild(sl);
    const swatch = {crimson:"#ff2a3c",violet:"#8b5cf6",emerald:"#10b981",gold:"#f59e0b",frost:"#38bdf8"};
    window.vex.skins.forEach((name) => {
      const b = document.createElement("button");
      b.innerHTML = '<span class="sw" style="background:' + swatch[name] + '"></span>' +
        name[0].toUpperCase() + name.slice(1);
      if (window.vex.getSkin() === name) b.className = "on";
      b.onclick = () => { skinRow.querySelectorAll("button").forEach(x => x.classList.remove("on"));
        b.classList.add("on"); window.vexSkin(name); };
      skinRow.appendChild(b);
    });
    const emRow = document.getElementById("emotes");
    const el = document.createElement("div"); el.className = "lbl";
    el.textContent = "Emote — whole-body motion + aura"; emRow.appendChild(el);
    window.vex.emotes.forEach((name) => {
      const b = document.createElement("button");
      b.textContent = name[0].toUpperCase() + name.slice(1);
      b.onclick = () => window.vexEmote(name);
      emRow.appendChild(b);
    });
  });
</script></body></html>
"""

PANEL = """<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Vex</title>
<style>html,body{margin:0;height:100%;overflow:hidden;background:
  radial-gradient(320px 320px at 50% 40%,rgba(255,120,140,.32),rgba(180,140,255,.30) 55%,#241538 100%)}
  #stage{position:absolute;inset:0}</style></head><body>
<div id="stage"></div>
<script>window.__vexPanel = true;</script>
__BOOT__
</body></html>
"""

for name, tpl in [("preview.html", PREVIEW), ("panel.html", PANEL)]:
    html = tpl.replace("__BOOT__", BOOT).replace("__VEX__", "window.__VEX_FORMA_PARTS=" + forma + ";\nwindow.__VEX_MODEL_B64=\"" + model_b64 + "\";\n" + vex).replace("__THREE__", three)
    (here / name).write_text(html)
    print(name, len(html))
