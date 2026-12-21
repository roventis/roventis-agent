/* Vex — original small evil anime demon, procedural Three.js. No external model.
   initVex(THREE, container, {onClick}) -> {setState, say, setReducedMotion, dispose}
   States: idle listening thinking speaking tool approval error pilot */
(function () {
  "use strict";
  function initVex(THREE, container, opts) {
    opts = opts || {};
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    container.appendChild(renderer.domElement);
    renderer.domElement.style.cssText = "display:block;width:100%;height:100%;cursor:pointer";
    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(34, 1, 0.1, 50);
    camera.position.set(0, 1.9, 8.1); camera.lookAt(0, 1.68, 0);

    // toon gradient map (3-step) — threejs-shaders/materials principle
    const grad = new THREE.DataTexture(new Uint8Array([90, 160, 255]), 3, 1, THREE.RedFormat);
    grad.minFilter = grad.magFilter = THREE.NearestFilter; grad.needsUpdate = true;
    const toon = (c, extra) => new THREE.MeshToonMaterial(Object.assign({ color: c, gradientMap: grad }, extra || {}));
    const basic = (c, extra) => new THREE.MeshBasicMaterial(Object.assign({ color: c }, extra || {}));

    scene.add(new THREE.AmbientLight(0xcfc4ff, 0.85));
    const key = new THREE.DirectionalLight(0xffffff, 1.6); key.position.set(3, 6, 5); scene.add(key);
    const rim = new THREE.PointLight(0xff2a3c, 26, 14); rim.position.set(-3.2, 2.6, -2.4); scene.add(rim);
    const fill = new THREE.PointLight(0x8b5cf6, 10, 12); fill.position.set(3, 1, 3); scene.add(fill);

    function glowTexture(inner, outer) {
      const c = document.createElement("canvas"); c.width = c.height = 128;
      const g = c.getContext("2d"), gr = g.createRadialGradient(64, 64, 2, 64, 64, 64);
      gr.addColorStop(0, inner); gr.addColorStop(0.35, outer); gr.addColorStop(1, "rgba(0,0,0,0)");
      g.fillStyle = gr; g.fillRect(0, 0, 128, 128);
      return new THREE.CanvasTexture(c);
    }
    const redGlowTex = glowTexture("rgba(255,90,100,0.95)", "rgba(255,42,60,0.35)");
    function glowSprite(tex, scale, opacity) {
      const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, transparent: true, opacity: opacity, blending: THREE.AdditiveBlending, depthWrite: false }));
      s.scale.set(scale, scale, 1); return s;
    }
    // backdrop halo
    const halo = glowSprite(glowTexture("rgba(139,92,246,0.55)", "rgba(255,42,60,0.18)"), 6.4, 0.85);
    halo.position.set(0, 1.9, -1.6); scene.add(halo);

    const root = new THREE.Group(); scene.add(root);
    const outlineMat = basic(0x07030d, { side: THREE.BackSide });
    function outlined(mesh, s) {
      const o = new THREE.Mesh(mesh.geometry, outlineMat);
      o.scale.setScalar(s || 1.045); mesh.add(o); return mesh;
    }
    function mesh(geo, mat, x, y, z) {
      const m = new THREE.Mesh(geo, mat); m.position.set(x || 0, y || 0, z || 0); return m;
    }

    /* ---------- BODY ---------- */
    const body = new THREE.Group(); root.add(body);
    const coatMat = toon(0x18102b), coatDark = toon(0x0e0820), trimMat = toon(0xb3122a);
    const coat = outlined(mesh(new THREE.CylinderGeometry(0.40, 0.66, 1.02, 24), coatMat, 0, 1.02, 0), 1.03);
    body.add(coat);
    const collar = mesh(new THREE.CylinderGeometry(0.52, 0.34, 0.34, 24, 1, true), coatDark, 0, 1.62, -0.04);
    collar.material = toon(0x0e0820, { side: THREE.DoubleSide }); body.add(collar);
    body.add(mesh(new THREE.TorusGeometry(0.44, 0.035, 10, 32), trimMat, 0, 1.52, 0)).children;
    body.children[body.children.length - 1].rotation.x = Math.PI / 2;
    const belt = mesh(new THREE.TorusGeometry(0.55, 0.045, 10, 32), trimMat, 0, 0.78, 0);
    belt.rotation.x = Math.PI / 2; body.add(belt);
    // core gem
    const gem = mesh(new THREE.OctahedronGeometry(0.13), basic(0xff2a3c), 0, 1.28, 0.42);
    body.add(gem);
    const gemGlow = glowSprite(redGlowTex, 0.85, 0.9); gemGlow.position.copy(gem.position); body.add(gemGlow);
    // cape (wavy plane, animated)
    const capeGeo = new THREE.PlaneGeometry(1.75, 1.85, 12, 14);
    const capeBase = capeGeo.attributes.position.array.slice();
    const cape = new THREE.Mesh(capeGeo, toon(0x2a0f33, { side: THREE.DoubleSide }));
    cape.position.set(0, 0.95, -0.42); cape.rotation.x = 0.16; body.add(cape);
    // arms + claw hands
    const arms = [];
    [-1, 1].forEach((side) => {
      const arm = new THREE.Group(); arm.position.set(0.42 * side, 1.42, 0);
      const upper = mesh(new THREE.CylinderGeometry(0.14, 0.17, 0.62, 14), coatMat, 0.10 * side, -0.24, 0);
      upper.rotation.z = 0.5 * side; arm.add(upper);
      const hand = mesh(new THREE.SphereGeometry(0.14, 16, 12), toon(0xffdfd2), 0.26 * side, -0.52, 0.03);
      arm.add(hand);
      for (let i = -1; i <= 1; i++) {
        const claw = mesh(new THREE.ConeGeometry(0.028, 0.14, 8), toon(0x1a1028),
          0.26 * side + i * 0.07, -0.66, 0.06);
        claw.rotation.x = Math.PI; arm.add(claw);
      }
      body.add(arm); arms.push(arm);
    });
    // legs + pointed boots
    [-1, 1].forEach((side) => {
      body.add(mesh(new THREE.CylinderGeometry(0.10, 0.09, 0.34, 12), coatDark, 0.20 * side, 0.42, 0));
      const boot = mesh(new THREE.ConeGeometry(0.13, 0.42, 14), toon(0x12081f), 0.20 * side, 0.16, 0.10);
      boot.rotation.x = Math.PI / 2.25; body.add(boot);
    });

    /* ---------- HEAD ---------- */
    const head = new THREE.Group(); head.position.set(0, 1.78, 0); root.add(head);
    const skin = toon(0xffd3c2);
    const skull = outlined(mesh(new THREE.SphereGeometry(0.80, 40, 30), skin, 0, 0.52, 0), 1.03);
    skull.scale.set(1, 0.94, 0.96); head.add(skull);
    // chin/jaw taper
    const jaw = mesh(new THREE.SphereGeometry(0.52, 28, 20), skin, 0, 0.10, 0.16);
    jaw.scale.set(0.92, 0.78, 0.9); head.add(jaw);
    // pointed ears
    [-1, 1].forEach((side) => {
      const ear = mesh(new THREE.ConeGeometry(0.16, 0.52, 14), skin, 0.82 * side, 0.52, -0.02);
      ear.rotation.z = -1.95 * side; ear.scale.z = 0.55; head.add(ear);
    });
    // blush / cheek shadow marks
    [-1, 1].forEach((side) => {
      const bl = mesh(new THREE.SphereGeometry(0.13, 14, 10), basic(0xff8fa0, { transparent: true, opacity: 0.5 }),
        0.47 * side, 0.22, 0.66);
      bl.scale.set(1.25, 0.55, 0.3); head.add(bl);
    });

    /* hair: back mass + spikes + fringe + side locks */
    const hairMat = toon(0x1b1136), hairTip = toon(0x8f1030);
    const hair = new THREE.Group(); head.add(hair);
    const backMass = outlined(mesh(new THREE.SphereGeometry(0.86, 36, 26), hairMat, 0, 0.66, -0.20), 1.03);
    backMass.scale.set(1.02, 1.0, 0.98); hair.add(backMass);
    const spikes = [];
    function spike(x, y, z, len, rad, rx, rz, tip) {
      const g = new THREE.Group(); g.position.set(x, y, z); g.rotation.set(rx, 0, rz);
      const s = mesh(new THREE.ConeGeometry(rad, len, 10), hairMat, 0, len / 2, 0);
      s.scale.z = 0.62; g.add(s);
      if (tip) {
        const t = mesh(new THREE.ConeGeometry(rad * 0.55, len * 0.38, 10), hairTip, 0, len * 0.86, 0);
        t.scale.z = 0.62; g.add(t);
      }
      hair.add(g); spikes.push(g); return g;
    }
    // crown spikes fanning up/out (deterministic layout, anime silhouette)
    const crown = [
      [0, 1.28, -0.05, 0.95, 0.30, -0.25, 0], [-0.38, 1.22, -0.02, 0.88, 0.28, -0.15, 0.55],
      [0.38, 1.22, -0.02, 0.88, 0.28, -0.15, -0.55], [-0.68, 1.05, -0.05, 0.78, 0.26, 0, 1.0],
      [0.68, 1.05, -0.05, 0.78, 0.26, 0, -1.0], [-0.20, 1.30, 0.22, 0.72, 0.24, 0.35, 0.25],
      [0.22, 1.30, 0.22, 0.78, 0.24, 0.35, -0.3], [0, 1.18, -0.45, 0.85, 0.30, -0.8, 0],
      [-0.55, 1.12, -0.38, 0.75, 0.26, -0.6, 0.6], [0.55, 1.12, -0.38, 0.75, 0.26, -0.6, -0.6],
    ];
    crown.forEach((c, i) => spike(c[0], c[1], c[2], c[3], c[4], c[5], c[6], i % 2 === 0));
    // fringe spikes down over forehead (between/above eyes, evil widow peak center)
    const fringe = [
      [0, 1.34, 0.58, 0.58, 0.20, 2.75, 0], [-0.34, 1.30, 0.56, 0.50, 0.19, 2.8, -0.35],
      [0.34, 1.30, 0.56, 0.50, 0.19, 2.8, 0.35], [-0.62, 1.05, 0.48, 0.62, 0.20, 2.9, -0.7],
      [0.62, 1.05, 0.48, 0.62, 0.20, 2.9, 0.7],
    ];
    fringe.forEach((c) => spike(c[0], c[1], c[2], c[3], c[4], c[5], c[6], false));
    // long side locks
    [-1, 1].forEach((side) => {
      spike(0.78 * side, 0.95, 0.18, 1.15, 0.22, 3.05, 0.28 * side, true);
      spike(0.70 * side, 0.80, -0.25, 1.3, 0.24, 3.1, 0.18 * side, false);
    });
    /* horns: segmented curved cones */
    [-1, 1].forEach((side) => {
      const horn = new THREE.Group(); horn.position.set(0.58 * side, 1.24, 0.10);
      let p = new THREE.Vector3(0, 0, 0), ang = 0.72 * side;
      for (let i = 0; i < 4; i++) {
        const seg = mesh(new THREE.ConeGeometry(0.165 - i * 0.034, 0.42, 12),
          toon(i % 2 ? 0x5c0a1c : 0x7a0e24), p.x, p.y + 0.19, p.z);
        seg.rotation.z = ang; horn.add(seg);
        p = p.clone().add(new THREE.Vector3(-Math.sin(ang) * 0.32, Math.cos(ang) * 0.32, 0));
        ang -= 0.34 * side;
      }
      head.add(horn);
    });

    /* eyes */
    function makeEye(side) {
      const eye = new THREE.Group(); eye.position.set(0.30 * side, 0.52, 0.70);
      const white = mesh(new THREE.SphereGeometry(0.185, 24, 18), basic(0xfff4f4));
      white.scale.set(0.95, 1.02, 0.42); eye.add(white);
      const iris = mesh(new THREE.SphereGeometry(0.125, 24, 18), basic(0xff1e38), 0, -0.01, 0.055);
      iris.scale.set(0.95, 1.08, 0.4); eye.add(iris);
      const pupil = mesh(new THREE.SphereGeometry(0.055, 16, 12), basic(0x14020a), 0, -0.01, 0.105);
      pupil.scale.set(0.62, 1.5, 0.35); eye.add(pupil); // slit pupil, evil
      const hl = mesh(new THREE.SphereGeometry(0.038, 12, 10), basic(0xffffff), -0.045, 0.075, 0.13);
      eye.add(hl);
      const hl2 = mesh(new THREE.SphereGeometry(0.018, 10, 8), basic(0xffc9d1), 0.05, -0.07, 0.13);
      eye.add(hl2);
      // upper lash line (thick arc)
      const lash = mesh(new THREE.TorusGeometry(0.175, 0.032, 8, 24, Math.PI * 0.95), basic(0x12061c), 0, 0.045, 0.075);
      lash.rotation.z = Math.PI * 0.03; lash.scale.set(0.95, 1.18, 1); eye.add(lash);
      // brow, angry angle
      const brow = mesh(new THREE.BoxGeometry(0.38, 0.065, 0.04), basic(0x12061c), 0.01 * side, 0.255, 0.10);
      brow.rotation.z = -0.52 * side; eye.add(brow);
      const glow = glowSprite(redGlowTex, 0.72, 0.55); glow.position.z = 0.10; eye.add(glow);
      // pilot reticle
      const ret = new THREE.Group(); ret.position.z = 0.16; ret.visible = false;
      ret.add(mesh(new THREE.TorusGeometry(0.21, 0.014, 8, 32), basic(0xff2a3c)));
      [[0.30, 0], [-0.30, 0], [0, 0.30], [0, -0.30]].forEach((q) => {
        const tick = mesh(new THREE.BoxGeometry(q[0] ? 0.11 : 0.02, q[1] ? 0.11 : 0.02, 0.01), basic(0xff2a3c), q[0], q[1], 0);
        ret.add(tick);
      });
      eye.add(ret);
      head.add(eye);
      return { eye, iris, pupil, brow, glow, ret, white };
    }
    const eyeL = makeEye(-1), eyeR = makeEye(1);
    // nose
    const nose = mesh(new THREE.ConeGeometry(0.035, 0.09, 8), toon(0xf2c4b2), 0, 0.34, 0.80);
    nose.rotation.x = Math.PI / 2.4; head.add(nose);

    /* mouth: smirk + opening jaw + fang */
    const mouth = new THREE.Group(); mouth.position.set(0.03, 0.08, 0.74); head.add(mouth);
    const mouthInner = mesh(new THREE.SphereGeometry(0.14, 20, 14), basic(0x4a0714), 0, -0.02, -0.02);
    mouthInner.scale.set(1.15, 0.18, 0.45); mouth.add(mouthInner);
    const tongue = mesh(new THREE.SphereGeometry(0.085, 16, 12), basic(0xd94f6a), 0, -0.055, 0.015);
    tongue.scale.set(1.1, 0.35, 0.5); tongue.visible = false; mouth.add(tongue);
    const smirk = mesh(new THREE.TorusGeometry(0.175, 0.024, 8, 24, Math.PI * 0.8), basic(0x57182a), 0.01, 0.015, 0.045);
    smirk.rotation.z = Math.PI * 1.08; smirk.scale.set(1.15, 0.72, 1); mouth.add(smirk);
    const fang = mesh(new THREE.ConeGeometry(0.042, 0.17, 8), basic(0xffffff), -0.13, -0.06, 0.05);
    fang.rotation.x = Math.PI; mouth.add(fang);
    const fang2 = mesh(new THREE.ConeGeometry(0.024, 0.09, 8), basic(0xffffff), 0.125, -0.035, 0.05);
    fang2.rotation.x = Math.PI; mouth.add(fang2);

    /* aura particles + ground ring */
    const P = 240, pGeo = new THREE.BufferGeometry(), pPos = new Float32Array(P * 3), pSeed = [];
    for (let i = 0; i < P; i++) {
      pSeed.push({ a: Math.random() * Math.PI * 2, r: 0.75 + Math.random() * 0.85, y: Math.random() * 3.1, s: 0.25 + Math.random() * 0.7 });
    }
    pGeo.setAttribute("position", new THREE.BufferAttribute(pPos, 3));
    const pMat = new THREE.PointsMaterial({ size: 0.075, map: redGlowTex, transparent: true, opacity: 0.85,
      blending: THREE.AdditiveBlending, depthWrite: false, color: 0xff4455 });
    const particles = new THREE.Points(pGeo, pMat); scene.add(particles);
    const ring = mesh(new THREE.TorusGeometry(0.95, 0.022, 8, 64), basic(0xff2a3c, { transparent: true, opacity: 0.8 }), 0, 0.06, 0);
    ring.rotation.x = Math.PI / 2; scene.add(ring);
    const ringGlow = glowSprite(redGlowTex, 2.6, 0.5); ringGlow.position.set(0, 0.10, 0); scene.add(ringGlow);

    /* speech bubble (HTML overlay) */
    const bubble = document.createElement("div");
    bubble.style.cssText = "position:absolute;left:50%;top:6px;transform:translateX(-50%) scale(.92);max-width:88%;" +
      "background:rgba(24,10,34,.92);color:#f5eeff;border:1px solid rgba(255,92,108,.65);border-radius:14px;" +
      "padding:7px 12px;font:600 13px/1.35 system-ui,sans-serif;text-align:center;opacity:0;pointer-events:none;" +
      "transition:opacity .18s,transform .18s;box-shadow:0 6px 24px rgba(255,42,60,.35);z-index:5";
    if (getComputedStyle(container).position === "static") container.style.position = "relative";
    container.appendChild(bubble);
    let bubbleTimer = 0;
    function say(text, ms) {
      if (!text) { bubble.style.opacity = "0"; return; }
      bubble.textContent = text;
      bubble.style.opacity = "1"; bubble.style.transform = "translateX(-50%) scale(1)";
      clearTimeout(bubbleTimer);
      bubbleTimer = setTimeout(() => { bubble.style.opacity = "0"; }, ms || 4200);
    }

    /* states */
    const STATES = {
      idle:      { eye: 0xff1e38, glow: 0.55, brow: -0.52, aura: 0xff4455, speed: 1,   ring: 0xff2a3c, tilt: 0,     lean: 0,    eyeY: 1,    mouth: 0 },
      listening: { eye: 0xff3355, glow: 0.95, brow: -0.18, aura: 0xff6680, speed: 1.6, ring: 0xff5c6c, tilt: 0.16,  lean: 0.06, eyeY: 1.14, mouth: 0.15 },
      thinking:  { eye: 0xb45cff, glow: 0.7,  brow: -0.55, aura: 0x9a6bff, speed: 0.6, ring: 0x8b5cf6, tilt: -0.10, lean: -0.03, eyeY: 0.72, mouth: 0 },
      speaking:  { eye: 0xff1e38, glow: 0.8,  brow: -0.35, aura: 0xff4455, speed: 1.3, ring: 0xff2a3c, tilt: 0.05,  lean: 0.04, eyeY: 1,    mouth: 1 },
      tool:      { eye: 0xff7a1e, glow: 0.9,  brow: -0.6,  aura: 0xff8a3c, speed: 2.4, ring: 0xff7a1e, tilt: 0,     lean: 0.08, eyeY: 0.9,  mouth: 0.25 },
      approval:  { eye: 0xffb02e, glow: 1.0,  brow: -0.08, aura: 0xffc44d, speed: 0.8, ring: 0xfbbf24, tilt: 0.20,  lean: 0.14, eyeY: 1.22, mouth: 0.3 },
      error:     { eye: 0x8f2436, glow: 0.3,  brow: -0.7,  aura: 0x7a3040, speed: 0.35, ring: 0x8f2436, tilt: -0.14, lean: -0.06, eyeY: 0.55, mouth: 0.1 },
      pilot:     { eye: 0xff0033, glow: 1.1,  brow: -0.65, aura: 0xff1e38, speed: 2.0, ring: 0xff0033, tilt: 0,     lean: 0.10, eyeY: 0.95, mouth: 0.2 },
    };
    let state = "idle", cfg = STATES.idle, reduced = false;
    function setState(name, bubbleText) {
      if (!STATES[name]) name = "idle";
      state = name; cfg = STATES[name];
      [eyeL, eyeR].forEach((e) => {
        e.iris.material.color.setHex(cfg.eye);
        e.glow.material.opacity = cfg.glow;
        e.ret.visible = name === "pilot";
      });
      pMat.color.setHex(cfg.aura); ring.material.color.setHex(cfg.ring);
      rim.color.setHex(cfg.ring);
      if (bubbleText) say(bubbleText);
    }

    /* interaction: mouse follow + click = push-to-talk/greeting */
    let mx = 0, my = 0;
    window.addEventListener("pointermove", (e) => {
      mx = (e.clientX / window.innerWidth) * 2 - 1;
      my = (e.clientY / window.innerHeight) * 2 - 1;
    });
    renderer.domElement.addEventListener("click", () => {
      say("Speak. I am listening, mortal.", 2600);
      setState("listening");
      if (window.ipc && window.ipc.postMessage) window.ipc.postMessage("mic");
      if (opts.onClick) opts.onClick();
    });

    function resize() {
      const w = container.clientWidth || 300, h = container.clientHeight || 340;
      renderer.setSize(w, h, false); camera.aspect = w / h; camera.updateProjectionMatrix();
    }
    resize(); window.addEventListener("resize", resize);
    if (window.ResizeObserver) new ResizeObserver(resize).observe(container);

    const clock = new THREE.Clock();
    let blinkAt = 1.6, blinkPhase = -1, raf = 0;
    const lerp = (a, b, t) => a + (b - a) * t;
    function animate() {
      raf = requestAnimationFrame(animate);
      const t = clock.getElapsedTime(), dt = Math.min(clock.getDelta ? 0.016 : 0.016, 0.05);
      const motion = reduced ? 0 : 1;
      // float + breathing
      root.position.y = Math.sin(t * 1.95) * 0.075 * motion;
      root.rotation.z = Math.sin(t * 0.9) * 0.02 * motion;
      body.scale.y = 1 + Math.sin(t * 2.6) * 0.012 * motion;
      // head follows mouse + state tilt/lean
      const shake = state === "error" ? Math.sin(t * 22) * 0.05 : 0;
      head.rotation.y = lerp(head.rotation.y, mx * 0.38 + shake, 0.07);
      head.rotation.x = lerp(head.rotation.x, my * 0.16 + cfg.lean, 0.07);
      head.rotation.z = lerp(head.rotation.z, cfg.tilt + Math.sin(t * 1.3) * 0.03 * motion, 0.06);
      // eyes dart in tool/pilot, look up thinking
      const dart = (state === "tool" || state === "pilot") ? Math.sin(t * 7.3) * 0.05 : 0;
      const lookY = state === "thinking" ? 0.05 : -my * 0.03;
      [eyeL, eyeR].forEach((e) => {
        e.iris.position.x = mx * 0.045 + dart; e.pupil.position.x = mx * 0.05 + dart;
        e.iris.position.y = -0.01 + lookY; e.pupil.position.y = -0.01 + lookY;
      });
      eyeL.brow.rotation.z = lerp(eyeL.brow.rotation.z, -cfg.brow, 0.1);
      eyeR.brow.rotation.z = lerp(eyeR.brow.rotation.z, cfg.brow, 0.1);
      // blink
      if (t > blinkAt && blinkPhase < 0) blinkPhase = 0;
      let blinkY = 1;
      if (blinkPhase >= 0) {
        blinkPhase += 0.14;
        blinkY = Math.max(0.06, Math.abs(Math.cos(blinkPhase * Math.PI)));
        if (blinkPhase >= 1) { blinkPhase = -1; blinkAt = t + 1.8 + Math.random() * 2.4; }
      }
      [eyeL, eyeR].forEach((e) => { e.eye.scale.y = cfg.eyeY * blinkY; });
      // mouth lip-sync
      let open = 0.12;
      if (cfg.mouth > 0) {
        const n = Math.abs(Math.sin(t * 13.7) * 0.6 + Math.sin(t * 23.1 + 1.3) * 0.4);
        open = 0.12 + cfg.mouth * n * 0.95;
      }
      mouthInner.scale.y = lerp(mouthInner.scale.y, open, 0.55);
      tongue.visible = open > 0.45;
      fang.position.y = -0.045 + open * 0.02;
      head.position.y = 1.78 + (state === "speaking" ? Math.sin(t * 6.5) * 0.018 * motion : 0);
      // arms gesture
      const gest = state === "tool" ? Math.sin(t * 9) * 0.5 : state === "speaking" ? Math.sin(t * 4.2) * 0.22 : Math.sin(t * 1.95) * 0.08;
      arms[0].rotation.z = 0.12 + gest * motion; arms[1].rotation.z = -0.12 - gest * motion;
      // hair + cape sway
      spikes.forEach((s, i) => { s.rotation.x += Math.sin(t * 2.2 + i * 1.7) * 0.0009 * motion; });
      const pos = capeGeo.attributes.position;
      for (let i = 0; i < pos.count; i++) {
        const bx = capeBase[i * 3], by = capeBase[i * 3 + 1];
        const sway = (0.85 - by) * 0.16;
        pos.setZ(i, Math.sin(t * 2.4 + bx * 3.1 + by * 2.2) * sway * motion
          + (state === "pilot" ? (0.85 - by) * 0.22 : 0));
      }
      pos.needsUpdate = true;
      // gem + ring pulse
      const pulse = 1 + Math.sin(t * (state === "listening" ? 7 : 3.2)) * 0.16;
      gem.scale.setScalar(pulse); gem.rotation.y = t * 1.4;
      gemGlow.material.opacity = 0.65 + Math.sin(t * 3.2) * 0.25;
      ring.scale.setScalar(1 + Math.sin(t * 2.6) * 0.045 * motion);
      ring.material.opacity = 0.55 + Math.sin(t * 2.6) * 0.3;
      halo.material.opacity = 0.7 + Math.sin(t * 1.7) * 0.18;
      // aura particles rise + swirl
      for (let i = 0; i < P; i++) {
        const s = pSeed[i];
        s.y += 0.0035 * s.s * cfg.speed * (reduced ? 0.15 : 1);
        if (s.y > 3.2) s.y = 0;
        const a = s.a + t * 0.55 * cfg.speed * motion;
        pPos[i * 3] = Math.cos(a) * s.r;
        pPos[i * 3 + 1] = s.y;
        pPos[i * 3 + 2] = Math.sin(a) * s.r - 0.1;
      }
      pGeo.attributes.position.needsUpdate = true;
      renderer.render(scene, camera);
    }
    animate();
    setState("idle");
    return {
      setState, say,
      setReducedMotion(v) { reduced = !!v; },
      dispose() { cancelAnimationFrame(raf); renderer.dispose(); container.removeChild(renderer.domElement); },
      renderer, scene, camera,
    };
  }
  window.initVex = initVex;
})();
