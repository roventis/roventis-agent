/* Vex v3 — original realistic-stylized evil demon, procedural Three.js + PBR.
   Real proportions (~6.5 heads), layered hair cards, canvas-generated
   diffuse/normal/roughness textures. Hard-surface parts (horns, pauldrons,
   buckle, clasp, aura ring) modeled in Forma (GPL-3.0, build-time only)
   and embedded as geometry data (window.__VEX_FORMA_PARTS).
   Honest label: procedural realistic-stylized, not a scanned photoreal human.
   initVex(THREE, container, {onClick}) -> {setState, say, setReducedMotion,
     dispose, setModel, getModel, getState, emote, getEmote, setSkin, getSkin,
     getHistory, clearHistory, skins, emotes}
   States: idle listening thinking speaking tool approval error pilot
   Skins (colour TINTS on the same outfit geometry, not new outfits):
     crimson (default) violet emerald gold frost
   Emotes (whole-body motion + aura/light colour; the generated model is
     static/unrigged, so no limb animation and no fake lip-sync):
     wave laugh angry celebrate sleep
   Every say() line is kept in a speech-history panel (last lines). */
(function () {
  "use strict";
  function initVex(THREE, container, opts) {
    opts = opts || {};
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    renderer.shadowMap.enabled = true;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.16; // v3.1 contrast
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    container.appendChild(renderer.domElement);
    renderer.domElement.style.cssText = "display:block;width:100%;height:100%;cursor:pointer";
    const scene = new THREE.Scene();
    const faceClose = /[?&]face=1/.test(location.search);
    // ?cam=x,y,z,tx,ty,tz explicit camera (detail close-up screenshots)
    const camM = location.search.match(/[?&]cam=([-\d.,]+)/);
    const camP = camM ? camM[1].split(",").map(Number) : null;
    const camera = new THREE.PerspectiveCamera(32, 1, 0.1, 60);
    if (camP && camP.length === 6) { camera.position.set(camP[0], camP[1], camP[2]); camera.lookAt(camP[3], camP[4], camP[5]); }
    else if (faceClose) { camera.position.set(0.25, 1.72, 0.85); camera.lookAt(0, 1.66, 0); }
    else { camera.position.set(0.3, 1.22, 3.15); camera.lookAt(0, 0.96, 0); }

    /* ---------- procedural PBR textures (canvas) ---------- */
    function canvasTex(size, draw, srgb) {
      const c = document.createElement("canvas"); c.width = c.height = size;
      draw(c.getContext("2d"), size);
      const t = new THREE.CanvasTexture(c);
      t.wrapS = t.wrapT = THREE.RepeatWrapping;
      t.anisotropy = 8;
      if (srgb) t.colorSpace = THREE.SRGBColorSpace;
      return t;
    }
    function noise(g, size, n, alpha, dark) {
      for (let i = 0; i < n; i++) {
        const v = Math.random();
        g.fillStyle = dark && v < 0.5 ? `rgba(60,30,25,${alpha})` : `rgba(255,255,255,${alpha * 0.7})`;
        g.fillRect(Math.random() * size, Math.random() * size, 1.4, 1.4);
      }
    }
    // height -> normal map (Sobel), OpenGL Y+
    function normalFromHeight(size, drawHeight, strength) {
      const c = document.createElement("canvas"); c.width = c.height = size;
      const g = c.getContext("2d"); drawHeight(g, size);
      const src = g.getImageData(0, 0, size, size).data;
      const out = g.createImageData(size, size);
      const h = (x, y) => src[(((y + size) % size) * size + ((x + size) % size)) * 4] / 255;
      for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
        const dx = (h(x + 1, y) - h(x - 1, y)) * strength;
        const dy = (h(x, y + 1) - h(x, y - 1)) * strength;
        const inv = 1 / Math.hypot(dx, dy, 1), i = (y * size + x) * 4;
        out.data[i] = (-dx * inv * 0.5 + 0.5) * 255;
        out.data[i + 1] = (dy * inv * 0.5 + 0.5) * 255;
        out.data[i + 2] = inv * 255; out.data[i + 3] = 255;
      }
      g.putImageData(out, 0, 0);
      const t = new THREE.CanvasTexture(c);
      t.wrapS = t.wrapT = THREE.RepeatWrapping;
      return t;
    }
    const skinMap = canvasTex(512, (g, s) => {
      const gr = g.createLinearGradient(0, 0, 0, s);
      gr.addColorStop(0, "#f7d3bd"); gr.addColorStop(0.55, "#f2c6ab"); gr.addColorStop(1, "#eab294");
      g.fillStyle = gr; g.fillRect(0, 0, s, s);
      for (let i = 0; i < 40; i++) { // soft blotches / blood flow
        const x = Math.random() * s, y = Math.random() * s, r = 30 + Math.random() * 90;
        const rg = g.createRadialGradient(x, y, 2, x, y, r);
        rg.addColorStop(0, Math.random() < 0.5 ? "rgba(214,120,105,0.10)" : "rgba(255,225,205,0.10)");
        rg.addColorStop(1, "rgba(0,0,0,0)"); g.fillStyle = rg;
        g.beginPath(); g.arc(x, y, r, 0, 7); g.fill();
      }
      noise(g, s, 9000, 0.05, true); // pores
    }, true);
    const skinNormal = normalFromHeight(512, (g, s) => {
      g.fillStyle = "#808080"; g.fillRect(0, 0, s, s); noise(g, s, 14000, 0.5, true);
    }, 0.7);
    const skinRough = canvasTex(256, (g, s) => {
      g.fillStyle = "#8c8c8c"; g.fillRect(0, 0, s, s); noise(g, s, 5000, 0.18, true);
    });
    function clothMaps(base, weave) {
      const map = canvasTex(512, (g, s) => {
        g.fillStyle = base; g.fillRect(0, 0, s, s);
        g.strokeStyle = weave; g.lineWidth = 1;
        for (let i = 0; i < s; i += 3) {
          g.globalAlpha = 0.16; g.beginPath(); g.moveTo(i, 0); g.lineTo(i, s); g.stroke();
          g.globalAlpha = 0.10; g.beginPath(); g.moveTo(0, i); g.lineTo(s, i); g.stroke();
        }
        g.globalAlpha = 1; noise(g, s, 3500, 0.05, true);
        for (let i = 0; i < 14; i++) { // fold shading streaks
          const x = Math.random() * s;
          const lg = g.createLinearGradient(x, 0, x + 26, 0);
          lg.addColorStop(0, "rgba(0,0,0,0)"); lg.addColorStop(0.5, "rgba(0,0,0,0.16)");
          lg.addColorStop(1, "rgba(255,255,255,0.05)");
          g.fillStyle = lg; g.fillRect(x, 0, 26, s);
        }
      }, true);
      const normal = normalFromHeight(512, (g, s) => {
        g.fillStyle = "#808080"; g.fillRect(0, 0, s, s);
        g.strokeStyle = "#a8a8a8";
        for (let i = 0; i < s; i += 3) { g.beginPath(); g.moveTo(i, 0); g.lineTo(i, s); g.stroke(); }
        noise(g, s, 4000, 0.3, true);
      }, 1.1);
      const rough = canvasTex(256, (g, s) => {
        g.fillStyle = "#d9d9d9"; g.fillRect(0, 0, s, s); noise(g, s, 6000, 0.16, true);
      });
      map.repeat.set(3, 3); normal.repeat.set(3, 3);
      return { map, normal, rough };
    }
    const coatTex = clothMaps("#2a1a47", "#4d3482");
    const capeTex = clothMaps("#2a0f2e", "#571f4d");
    const leatherMap = canvasTex(512, (g, s) => {
      g.fillStyle = "#241019"; g.fillRect(0, 0, s, s);
      for (let i = 0; i < 260; i++) { // cracks / grain cells
        g.strokeStyle = `rgba(0,0,0,${0.12 + Math.random() * 0.2})`;
        g.lineWidth = 0.8;
        const x = Math.random() * s, y = Math.random() * s, r = 4 + Math.random() * 16;
        g.beginPath(); g.arc(x, y, r, Math.random() * 3, Math.random() * 3 + 2); g.stroke();
      }
      noise(g, s, 6000, 0.06, true);
    }, true);
    const leatherNormal = normalFromHeight(512, (g, s) => {
      g.fillStyle = "#808080"; g.fillRect(0, 0, s, s);
      for (let i = 0; i < 260; i++) {
        g.strokeStyle = "rgba(40,40,40,0.7)";
        const x = Math.random() * s, y = Math.random() * s, r = 4 + Math.random() * 16;
        g.beginPath(); g.arc(x, y, r, 0, 7); g.stroke();
      }
    }, 1.4);
    const hairAlpha = canvasTex(256, (g, s) => {
      g.clearRect(0, 0, s, s);
      for (let i = 0; i < 130; i++) {
        const x = (i / 130) * s + (Math.random() - 0.5) * 3;
        const grad = g.createLinearGradient(0, 0, 0, s);
        const tip = Math.random() < 0.22;
        grad.addColorStop(0, "rgba(38,26,64,1)");
        grad.addColorStop(0.7, tip ? "rgba(120,20,44,1)" : "rgba(24,16,44,1)");
        grad.addColorStop(1, "rgba(10,6,22,0)");
        g.strokeStyle = grad; g.lineWidth = 1.1 + Math.random() * 1.6;
        g.beginPath(); g.moveTo(x, 0);
        g.quadraticCurveTo(x + (Math.random() - 0.5) * 14, s * 0.55, x + (Math.random() - 0.5) * 8, s);
        g.stroke();
      }
      // shine band
      const sh = g.createLinearGradient(0, s * 0.18, 0, s * 0.42);
      sh.addColorStop(0, "rgba(190,170,255,0)"); sh.addColorStop(0.5, "rgba(190,170,255,0.20)");
      sh.addColorStop(1, "rgba(190,170,255,0)");
      g.fillStyle = sh; g.fillRect(0, s * 0.18, s, s * 0.24);
    }, true);
    function irisTex() {
      return canvasTex(256, (g, s) => {
        const c = s / 2;
        const rg = g.createRadialGradient(c, c, 8, c, c, c);
        rg.addColorStop(0, "#5c020e"); rg.addColorStop(0.35, "#c40f28");
        rg.addColorStop(0.75, "#ff2438"); rg.addColorStop(0.94, "#7a0a1a"); rg.addColorStop(1, "#2a0208");
        g.fillStyle = rg; g.beginPath(); g.arc(c, c, c, 0, 7); g.fill();
        for (let i = 0; i < 220; i++) { // radial fibers
          const a = Math.random() * Math.PI * 2, r0 = 14 + Math.random() * 30, r1 = c * (0.72 + Math.random() * 0.24);
          g.strokeStyle = Math.random() < 0.5 ? "rgba(255,120,130,0.35)" : "rgba(70,0,10,0.4)";
          g.lineWidth = 1;
          g.beginPath(); g.moveTo(c + Math.cos(a) * r0, c + Math.sin(a) * r0);
          g.lineTo(c + Math.cos(a) * r1, c + Math.sin(a) * r1); g.stroke();
        }
      }, true);
    }

    /* ---------- environment + lights ---------- */
    const envTex = canvasTex(512, (g, s) => {
      const gr = g.createLinearGradient(0, 0, 0, s);
      gr.addColorStop(0, "#4a3a72"); gr.addColorStop(0.45, "#1c1030");
      gr.addColorStop(0.72, "#0d0716"); gr.addColorStop(1, "#30060e");
      g.fillStyle = gr; g.fillRect(0, 0, s, s);
      const win = g.createRadialGradient(s * 0.72, s * 0.3, 4, s * 0.72, s * 0.3, s * 0.22);
      win.addColorStop(0, "rgba(255,240,230,0.95)"); win.addColorStop(1, "rgba(255,240,230,0)");
      g.fillStyle = win; g.fillRect(0, 0, s, s);
      const red = g.createRadialGradient(s * 0.16, s * 0.55, 4, s * 0.16, s * 0.55, s * 0.3);
      red.addColorStop(0, "rgba(255,42,60,0.8)"); red.addColorStop(1, "rgba(255,42,60,0)");
      g.fillStyle = red; g.fillRect(0, 0, s, s);
    }, true);
    envTex.mapping = THREE.EquirectangularReflectionMapping;
    scene.environment = envTex;
    scene.environmentIntensity = 0.42; // v3.1 less wash = less clay
    scene.add(new THREE.HemisphereLight(0xf3eaff, 0x2a1838, 0.32));
    const key = new THREE.DirectionalLight(0xfff1e6, 3.8);
    key.position.set(2.3, 3.4, 1.9); // v3.1 harder side key for shade detail key.castShadow = true;
    key.shadow.mapSize.set(1024, 1024);
    key.shadow.camera.left = -1.2; key.shadow.camera.right = 1.2;
    key.shadow.camera.top = 2.4; key.shadow.camera.bottom = -0.4;
    key.shadow.bias = -0.0004; key.shadow.radius = 4;
    scene.add(key);
    const rim = new THREE.PointLight(0xff2a3c, 22, 9); rim.position.set(-1.7, 1.9, -1.4); scene.add(rim);
    const fill = new THREE.PointLight(0xdfe8ff, 2.6, 9); fill.position.set(1.8, 0.8, 1.6); scene.add(fill);
    scene.add(new THREE.AmbientLight(0xcfc4ea, 0.20));

    function glowTexture(inner, outer) {
      const c = document.createElement("canvas"); c.width = c.height = 128;
      const g = c.getContext("2d"), gr = g.createRadialGradient(64, 64, 2, 64, 64, 64);
      gr.addColorStop(0, inner); gr.addColorStop(0.35, outer); gr.addColorStop(1, "rgba(0,0,0,0)");
      g.fillStyle = gr; g.fillRect(0, 0, 128, 128);
      return new THREE.CanvasTexture(c);
    }
    const redGlowTex = glowTexture("rgba(255,90,100,0.95)", "rgba(255,42,60,0.35)");
    function glowSprite(tex, scale, opacity) {
      const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: tex, transparent: true, opacity,
        blending: THREE.AdditiveBlending, depthWrite: false }));
      s.scale.set(scale, scale, 1); return s;
    }
    const halo = glowSprite(glowTexture("rgba(139,92,246,0.5)", "rgba(255,42,60,0.16)"), 3.4, 0.8);
    halo.position.set(0, 1.05, -0.9); scene.add(halo);
    const ground = new THREE.Mesh(new THREE.CircleGeometry(1.1, 40),
      new THREE.ShadowMaterial({ opacity: 0.42 }));
    ground.rotation.x = -Math.PI / 2; ground.position.y = 0.001; ground.receiveShadow = true;
    scene.add(ground);

    /* ---------- materials ---------- */
    const skinMat = new THREE.MeshPhysicalMaterial({
      map: skinMap, normalMap: skinNormal, normalScale: new THREE.Vector2(0.35, 0.35),
      roughnessMap: skinRough, roughness: 0.62, metalness: 0,
      sheen: 0.5, sheenColor: new THREE.Color(0xff9a8a), sheenRoughness: 0.6,
      clearcoat: 0.08, clearcoatRoughness: 0.7,
    });
    const coatMat = new THREE.MeshStandardMaterial({
      map: coatTex.map, normalMap: coatTex.normal, roughnessMap: coatTex.rough,
      roughness: 0.88, metalness: 0,
    });
    const capeMat = new THREE.MeshStandardMaterial({
      map: capeTex.map, normalMap: capeTex.normal, roughnessMap: capeTex.rough,
      roughness: 0.9, metalness: 0, side: THREE.DoubleSide,
    });
    const leatherMat = new THREE.MeshStandardMaterial({
      map: leatherMap, normalMap: leatherNormal, roughness: 0.52, metalness: 0.05,
    });
    const trimMat = new THREE.MeshStandardMaterial({ color: 0x8f1226, roughness: 0.42, metalness: 0.55 });
    const hairMat = new THREE.MeshStandardMaterial({
      map: hairAlpha, alphaTest: 0.32, side: THREE.DoubleSide,
      roughness: 0.46, metalness: 0.08,
    });
    const hairSolidMat = new THREE.MeshStandardMaterial({ color: 0x1d1438, roughness: 0.5, metalness: 0.08 });
    const darkMat = new THREE.MeshStandardMaterial({ color: 0x120a20, roughness: 0.6 });

    const root = new THREE.Group(); scene.add(root);
    function mesh(geo, mat, x, y, z, parent) {
      const m = new THREE.Mesh(geo, mat);
      m.position.set(x || 0, y || 0, z || 0);
      m.castShadow = true;
      (parent || root).add(m);
      return m;
    }
    function capsule(r, len, mat, x, y, z, parent) {
      return mesh(new THREE.CapsuleGeometry(r, len, 8, 20), mat, x, y, z, parent);
    }
    // limb segment between two points (real joint placement)
    function limb(a, b, r, mat, parent) {
      const dir = new THREE.Vector3().subVectors(b, a);
      const len = dir.length();
      const m = capsule(r, Math.max(0.01, len - r * 1.2), mat, 0, 0, 0, parent);
      m.position.copy(a).addScaledVector(dir, 0.5);
      m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir.normalize());
      return m;
    }
    const V = (x, y, z) => new THREE.Vector3(x, y, z);

    /* ---------- LEGS (real: thigh, knee, shin, boot) ---------- */
    const legs = [];
    [-1, 1].forEach((side) => {
      const leg = new THREE.Group(); root.add(leg); legs.push(leg);
      const hip = V(0.095 * side, 0.94, 0), knee = V(0.105 * side, 0.52, 0.015),
        ankle = V(0.11 * side, 0.13, 0);
      limb(hip, knee, 0.082, coatMat, leg);                       // thigh (trousers)
      mesh(new THREE.SphereGeometry(0.062, 20, 16), coatMat, knee.x, knee.y, knee.z, leg);
      limb(knee, ankle, 0.055, leatherMat, leg);                  // shin (boot shaft)
      // boot foot: heel + toe box + pointed toe
      const foot = mesh(new THREE.BoxGeometry(0.095, 0.07, 0.24), leatherMat,
        0.11 * side, 0.045, 0.055, leg);
      foot.geometry.translate(0, 0, 0);
      const toe = mesh(new THREE.ConeGeometry(0.048, 0.13, 16), leatherMat,
        0.11 * side, 0.04, 0.22, leg);
      toe.rotation.x = Math.PI / 2; toe.scale.y = 1; toe.scale.x = 1;
      mesh(new THREE.BoxGeometry(0.09, 0.05, 0.07), leatherMat, 0.11 * side, 0.025, -0.045, leg); // heel
      const strap = mesh(new THREE.TorusGeometry(0.062, 0.012, 8, 24), trimMat,
        ankle.x, 0.20, ankle.z, leg);
      strap.rotation.x = Math.PI / 2;
    });

    /* ---------- TORSO (lathe coat, chest, waist, pelvis) ---------- */
    const body = new THREE.Group(); root.add(body);
    const coatProfile = [
      [0.001, 0.80], [0.20, 0.80], [0.215, 0.88], [0.19, 0.97], [0.155, 1.06],
      [0.138, 1.14], [0.17, 1.26], [0.195, 1.36], [0.20, 1.43], [0.16, 1.50],
      [0.075, 1.545], [0.001, 1.55],
    ].map((p) => new THREE.Vector2(p[0], p[1]));
    const coat = mesh(new THREE.LatheGeometry(coatProfile, 40), coatMat, 0, 0, 0, body);
    coat.scale.set(1.02, 1, 0.78); // elliptical torso cross-section
    // coat skirt flare (open, tattered-ish hem via alpha-free geometry)
    const skirtProfile = [[0.20, 0.92], [0.24, 0.78], [0.285, 0.62], [0.31, 0.50]]
      .map((p) => new THREE.Vector2(p[0], p[1]));
    const skirt = mesh(new THREE.LatheGeometry(skirtProfile, 40), coatMat, 0, 0, 0, body);
    skirt.scale.set(1.1, 1, 0.85);
    skirt.material = coatMat;
    // chest V opening (skin) + collar
    const chest = mesh(new THREE.SphereGeometry(0.07, 24, 18), skinMat, 0, 1.505, 0.055, body);
    chest.scale.set(0.75, 0.8, 0.45);
    const collar = mesh(new THREE.CylinderGeometry(0.15, 0.10, 0.13, 28, 1, true),
      new THREE.MeshStandardMaterial({ map: coatTex.map, roughness: 0.85, side: THREE.DoubleSide }),
      0, 1.50, -0.03, body);
    collar.rotation.x = 0.10;
    // belt + trim lines
    const belt = mesh(new THREE.TorusGeometry(0.168, 0.028, 10, 36), leatherMat, 0, 1.02, 0, body);
    belt.rotation.x = Math.PI / 2; belt.scale.set(1.12, 0.85, 1);
    [1.30, 1.20].forEach((y) => {
      const t = mesh(new THREE.TorusGeometry(0.185, 0.008, 8, 36), trimMat, 0, y, 0, body);
      t.rotation.x = Math.PI / 2; t.scale.set(1.12, 0.84, 1);
    });
    // core gem in clasp
    const gem = mesh(new THREE.OctahedronGeometry(0.038),
      new THREE.MeshPhysicalMaterial({ color: 0xff1e38, emissive: 0xff1e38, emissiveIntensity: 1.6,
        roughness: 0.15, metalness: 0.1, clearcoat: 1 }), 0, 1.375, 0.175, body);
    const gemGlow = glowSprite(redGlowTex, 0.34, 0.85); gemGlow.position.copy(gem.position); body.add(gemGlow);
    // cape (wavy cloth)
    const capeGeo = new THREE.PlaneGeometry(0.72, 1.25, 16, 20);
    const capeBase = capeGeo.attributes.position.array.slice();
    const cape = new THREE.Mesh(capeGeo, capeMat);
    cape.position.set(0, 0.92, -0.20); cape.rotation.x = 0.10; cape.castShadow = true;
    body.add(cape);

    /* ---------- ARMS (shoulder, elbow, forearm, hand+fingers) ---------- */
    const arms = [];
    [-1, 1].forEach((side) => {
      const arm = new THREE.Group(); arm.position.set(0.225 * side, 1.445, 0); body.add(arm);
      const elbow = V(0.07 * side, -0.26, 0.02), wrist = V(0.10 * side, -0.50, 0.11);
      limb(V(0, 0, 0), elbow, 0.050, coatMat, arm);               // upper arm (sleeve)
      mesh(new THREE.SphereGeometry(0.048, 18, 14), coatMat, elbow.x, elbow.y, elbow.z, arm);
      limb(elbow, wrist, 0.042, skinMat, arm);                    // forearm (skin)
      const cuff = mesh(new THREE.CylinderGeometry(0.055, 0.065, 0.09, 20), leatherMat,
        wrist.x - 0.008 * side, wrist.y + 0.045, wrist.z - 0.01, arm);
      cuff.rotation.z = 0.12 * side;
      // hand: palm + 4 fingers + thumb, slight claw curl
      const hand = new THREE.Group(); hand.position.copy(wrist); arm.add(hand);
      const palm = mesh(new THREE.SphereGeometry(0.040, 18, 14), skinMat, 0, -0.035, 0.005, hand);
      palm.scale.set(0.85, 1.15, 0.45);
      for (let f = 0; f < 4; f++) {
        const fx = (-0.027 + f * 0.018) * (side > 0 ? 1 : 1);
        const base = V(fx, -0.085, 0.008), mid = V(fx, -0.125, 0.018), tip = V(fx, -0.15, 0.035);
        limb(base, mid, 0.0085, skinMat, hand);
        limb(mid, tip, 0.007, skinMat, hand);
        const claw = mesh(new THREE.ConeGeometry(0.006, 0.028, 8), darkMat, tip.x, tip.y - 0.012, tip.z + 0.006, hand);
        claw.rotation.x = Math.PI * 0.82;
      }
      limb(V(-0.04 * side, -0.045, 0.012), V(-0.058 * side, -0.085, 0.03), 0.009, skinMat, hand); // thumb
      arms.push(arm);
    });

    /* ---------- NECK + HEAD (real face) ---------- */
    const head = new THREE.Group(); head.position.set(0, 1.52, 0); root.add(head);
    const neck = capsule(0.048, 0.07, skinMat, 0, 0.045, 0, head);
    neck.scale.z = 0.9;
    const skull = mesh(new THREE.SphereGeometry(0.142, 48, 36), skinMat, 0, 0.205, 0, head);
    skull.scale.set(0.88, 1.08, 0.96);
    // jaw + chin taper
    const jaw = mesh(new THREE.SphereGeometry(0.088, 36, 26), skinMat, 0, 0.118, 0.018, head);
    jaw.scale.set(0.80, 0.90, 0.90);
    const chin = mesh(new THREE.SphereGeometry(0.042, 24, 18), skinMat, 0, 0.055, 0.055, head);
    chin.scale.set(0.9, 0.75, 0.9);
    // cheekbones
    [-1, 1].forEach((side) => {
      // pointed ears
      const ear = mesh(new THREE.ConeGeometry(0.026, 0.11, 16), skinMat, 0.125 * side, 0.20, -0.005, head);
      ear.rotation.z = -1.85 * side; ear.scale.z = 0.5;
      const inner = mesh(new THREE.ConeGeometry(0.014, 0.07, 12),
        new THREE.MeshStandardMaterial({ color: 0xc97f72, roughness: 0.7 }),
        0.128 * side, 0.20, 0.008, head);
      inner.rotation.z = -1.85 * side; inner.scale.z = 0.35;
    });
    // nose: bridge + tip + nostril shadow
    const bridge = mesh(new THREE.BoxGeometry(0.016, 0.06, 0.022), skinMat, 0, 0.180, 0.118, head);
    bridge.rotation.x = 0.18;
    const noseTip = mesh(new THREE.SphereGeometry(0.015, 18, 14), skinMat, 0, 0.146, 0.128, head);
    noseTip.scale.set(1.15, 0.8, 0.9);
    /* eyes: almond white, textured iris, slit pupil, lids, lashes, brows */
    function makeEye(side) {
      const eye = new THREE.Group(); eye.position.set(0.050 * side, 0.212, 0.118); head.add(eye);
      const white = mesh(new THREE.SphereGeometry(0.0265, 28, 20),
        new THREE.MeshPhysicalMaterial({ color: 0xf7ecec, roughness: 0.18, clearcoat: 0.9 }),
        0, 0, 0, eye);
      white.scale.set(1.18, 0.82, 0.55);
      const iris = mesh(new THREE.CircleGeometry(0.016, 28),
        new THREE.MeshBasicMaterial({ map: irisTex() }), 0, 0, 0.0145, eye);
      const pupil = mesh(new THREE.SphereGeometry(0.0058, 14, 12),
        new THREE.MeshBasicMaterial({ color: 0x0d0105 }), 0, 0, 0.0155, eye);
      pupil.scale.set(0.55, 1.45, 0.3);
      mesh(new THREE.SphereGeometry(0.0032, 10, 8),
        new THREE.MeshBasicMaterial({ color: 0xffffff }), -0.005, 0.006, 0.017, eye);
      // upper eyelid (skin shell, blink by scale) + lash line
      const lid = mesh(new THREE.SphereGeometry(0.0285, 28, 14, 0, Math.PI * 2, 0, Math.PI * 0.52),
        skinMat, 0, 0.002, 0.001, eye);
      lid.scale.set(1.18, 0.85, 0.58); lid.rotation.x = -0.35;
      const lash = mesh(new THREE.TorusGeometry(0.028, 0.0035, 8, 28, Math.PI * 0.95),
        new THREE.MeshStandardMaterial({ color: 0x14081c, roughness: 0.55 }), 0, 0.004, 0.011, eye);
      lash.scale.set(1.15, 0.8, 1); lash.rotation.z = Math.PI * 0.02;
      // angry brow: curved tube
      const browCurve = new THREE.CatmullRomCurve3([
        V(-0.032 * side, 0.030, 0.012), V(-0.005 * side, 0.040, 0.016), V(0.030 * side, 0.052, 0.010),
      ]);
      const brow = mesh(new THREE.TubeGeometry(browCurve, 12, 0.0036, 8), hairSolidMat, 0, 0.012, 0, eye);
      const glow = glowSprite(redGlowTex, 0.11, 0.5); glow.position.z = 0.02; eye.add(glow);
      const ret = new THREE.Group(); ret.position.z = 0.03; ret.visible = false;
      ret.add(mesh(new THREE.TorusGeometry(0.034, 0.0022, 8, 32),
        new THREE.MeshBasicMaterial({ color: 0xff2a3c }), 0, 0, 0, ret));
      eye.add(ret);
      return { eye, iris, pupil, brow, glow, ret, lid };
    }
    const eyeL = makeEye(-1), eyeR = makeEye(1);
    /* mouth: lips, smirk, interior, fangs, tongue */
    const mouth = new THREE.Group(); mouth.position.set(0.004, 0.092, 0.112); head.add(mouth);
    const mouthInner = mesh(new THREE.SphereGeometry(0.026, 20, 14),
      new THREE.MeshStandardMaterial({ color: 0x4a0714, roughness: 0.5 }), 0, -0.004, -0.008, mouth);
    mouthInner.scale.set(1.05, 0.14, 0.45);
    const tongue = mesh(new THREE.SphereGeometry(0.009, 16, 12),
      new THREE.MeshPhysicalMaterial({ color: 0xc94a62, roughness: 0.35, clearcoat: 0.6 }),
      0, -0.011, 0.002, mouth);
    tongue.scale.set(1.15, 0.4, 0.7); tongue.visible = false;
    const lipMat = new THREE.MeshPhysicalMaterial({ color: 0xa84a58, roughness: 0.42, clearcoat: 0.5 });
    const upperLip = mesh(new THREE.TorusGeometry(0.027, 0.0062, 10, 28, Math.PI * 0.92), lipMat, 0, 0.003, 0.006, mouth);
    upperLip.rotation.z = Math.PI * 1.04; upperLip.scale.set(1.18, 0.62, 1);
    const lowerLip = mesh(new THREE.TorusGeometry(0.024, 0.0075, 10, 28, Math.PI * 0.85), lipMat, 0, -0.009, 0.005, mouth);
    lowerLip.rotation.z = Math.PI * 1.07; lowerLip.scale.set(1.12, 0.6, 1);
    const fangMat = new THREE.MeshPhysicalMaterial({ color: 0xfff6ec, roughness: 0.25, clearcoat: 0.7 });
    const fang = mesh(new THREE.ConeGeometry(0.005, 0.026, 10), fangMat, -0.020, -0.010, 0.010, mouth);
    fang.rotation.x = Math.PI;
    const fang2 = mesh(new THREE.ConeGeometry(0.004, 0.019, 10), fangMat, 0.023, -0.008, 0.010, mouth);
    fang2.rotation.x = Math.PI;

    /* ---------- HAIR: layered cards + scalp shell ---------- */
    const hair = new THREE.Group(); head.add(hair);
    const scalp = mesh(new THREE.SphereGeometry(0.150, 40, 28, 0, Math.PI * 2, 0, Math.PI * 0.52),
      hairSolidMat, 0, 0.235, -0.028, hair);
    scalp.scale.set(0.92, 1.02, 1.0); scalp.rotation.x = -0.52;
    const hairCards = [];
    function hairCard(x, y, z, w, len, rx, ry, rz, bend) {
      const geo = new THREE.PlaneGeometry(w, len, 1, 8);
      const pos = geo.attributes.position;
      for (let i = 0; i < pos.count; i++) {
        const py = pos.getY(i), t = (len / 2 - py) / len; // 0 top -> 1 tip
        pos.setZ(i, Math.sin(t * Math.PI * 0.62) * bend);
        pos.setX(i, pos.getX(i) * (1 - t * 0.55)); // taper
      }
      geo.computeVertexNormals();
      geo.translate(0, -len / 2, 0);
      const card = new THREE.Mesh(geo, hairMat);
      card.position.set(x, y, z); card.rotation.set(rx, ry, rz);
      card.castShadow = true;
      hair.add(card); hairCards.push(card);
      return card;
    }
    // deterministic pseudo-random
    let seed = 7; const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
    // crown sweep-back layers
    for (let i = 0; i < 40; i++) {
      const a = (i / 40) * Math.PI * 2, r = 0.085 + rnd() * 0.035;
      hairCard(Math.cos(a) * r * 0.92, 0.335 - Math.abs(Math.sin(a)) * 0.02, Math.sin(a) * r - 0.015,
        0.055 + rnd() * 0.03, 0.30 + rnd() * 0.16,
        0.55 + Math.sin(a) * 0.5, -a + Math.PI / 2, (rnd() - 0.5) * 0.35, 0.05);
    }
    // fringe over forehead (parted, evil widow peak center longer)
    for (let i = 0; i < 13; i++) {
      const t = i / 12, x = -0.095 + t * 0.19;
      const center = 1 - Math.abs(t - 0.5) * 2;
      hairCard(x, 0.335, 0.082 - Math.abs(t - 0.5) * 0.05,
        0.05, 0.10 + center * 0.06 + rnd() * 0.03,
        0.32, (t - 0.5) * 0.7, (t - 0.5) * 0.55, 0.028);
    }
    // long side locks past shoulders
    [-1, 1].forEach((side) => {
      for (let i = 0; i < 7; i++) {
        hairCard(0.115 * side + (rnd() - 0.5) * 0.02, 0.30 - i * 0.012, 0.045 - i * 0.018,
          0.05, 0.42 + rnd() * 0.14, 0.12, side * 0.5, side * (0.10 + rnd() * 0.12), 0.035);
      }
      // back length
      for (let i = 0; i < 6; i++) {
        hairCard((rnd() - 0.5) * 0.16, 0.32, -0.115,
          0.06, 0.55 + rnd() * 0.18, -0.22, (rnd() - 0.5) * 0.6, (rnd() - 0.5) * 0.3, 0.05);
      }
    });

    /* ---------- Forma hard-surface parts (embedded geometry) ---------- */
    const formaGroup = new THREE.Group(); root.add(formaGroup);
    (function loadForma() {
      const parts = window.__VEX_FORMA_PARTS;
      if (!parts) return;
      const mats = {
        horn: new THREE.MeshStandardMaterial({ color: 0x52101e, roughness: 0.36, metalness: 0.12 }),
        darksteel: new THREE.MeshStandardMaterial({ color: 0x2a2138, roughness: 0.3, metalness: 0.92 }),
        bloodmetal: new THREE.MeshStandardMaterial({ color: 0x8c1424, roughness: 0.24, metalness: 0.95 }),
        auraring: new THREE.MeshStandardMaterial({ color: 0xe61a2e, emissive: 0xff1e38,
          emissiveIntensity: 1.5, roughness: 0.3, metalness: 0.6 }),
      };
      parts.forEach((p) => {
        const geo = new THREE.BufferGeometry();
        geo.setAttribute("position", new THREE.Float32BufferAttribute(p.positions, 3));
        if (p.normals) geo.setAttribute("normal", new THREE.Float32BufferAttribute(p.normals, 3));
        else geo.computeVertexNormals();
        if (p.indices) geo.setIndex(p.indices);
        const m = new THREE.Mesh(geo, mats[p.material] || mats.darksteel);
        m.castShadow = true;
        m.name = p.name;
        formaGroup.add(m);
      });
    })();
    const ringGlow = glowSprite(redGlowTex, 1.15, 0.45);
    ringGlow.position.set(0, 0.06, 0); scene.add(ringGlow);

    /* aura particles */
    const P = 200, pGeo = new THREE.BufferGeometry(), pPos = new Float32Array(P * 3), pSeed = [];
    for (let i = 0; i < P; i++) pSeed.push({ a: Math.random() * 6.28, r: 0.34 + Math.random() * 0.5,
      y: Math.random() * 1.9, s: 0.25 + Math.random() * 0.7 });
    pGeo.setAttribute("position", new THREE.BufferAttribute(pPos, 3));
    const pMat = new THREE.PointsMaterial({ size: 0.02, map: redGlowTex, transparent: true, opacity: 0.85,
      blending: THREE.AdditiveBlending, depthWrite: false, color: 0xff4455 });
    scene.add(new THREE.Points(pGeo, pMat));

    /* speech bubble */
    const bubble = document.createElement("div");
    bubble.style.cssText = "position:absolute;left:50%;top:6px;transform:translateX(-50%) scale(.92);max-width:88%;" +
      "background:rgba(24,10,34,.92);color:#f5eeff;border:1px solid rgba(255,92,108,.65);border-radius:14px;" +
      "padding:7px 12px;font:600 13px/1.35 system-ui,sans-serif;text-align:center;opacity:0;pointer-events:none;" +
      "transition:opacity .18s,transform .18s;box-shadow:0 6px 24px rgba(255,42,60,.35);z-index:5";
    if (getComputedStyle(container).position === "static") container.style.position = "relative";
    container.appendChild(bubble);

    /* speech history: every line say() shows, listed in a small panel.
       Expanded in preview, collapsed to a toggle in the panel/pet view. */
    const history = [];
    const histEl = document.createElement("div");
    histEl.className = "vex-history";
    histEl.style.cssText = "position:absolute;left:8px;bottom:8px;z-index:6;max-width:74%;" +
      "background:rgba(18,8,28,.88);color:#e9defc;border:1px solid var(--vex-accent,rgba(255,92,108,.55));" +
      "border-radius:12px;padding:6px 9px;font:500 11px/1.45 system-ui,sans-serif;" +
      "box-shadow:0 6px 20px rgba(0,0,0,.45)";
    histEl.innerHTML = '<div style="display:flex;gap:8px;align-items:center;justify-content:space-between">' +
      '<b style="letter-spacing:.08em;font-size:10px;opacity:.85">SPEECH HISTORY</b>' +
      '<button type="button" data-vex-clear style="background:none;border:0;color:inherit;cursor:pointer;' +
      'font:inherit;font-size:10px;opacity:.7;padding:0">clear</button></div>' +
      '<ul data-vex-lines style="list-style:none;margin:4px 0 0;padding:0;max-height:96px;overflow-y:auto"></ul>';
    const histToggle = document.createElement("button");
    histToggle.type = "button"; histToggle.textContent = "history";
    histToggle.style.cssText = "position:absolute;right:8px;bottom:8px;z-index:6;cursor:pointer;" +
      "background:rgba(18,8,28,.85);color:#e9defc;border:1px solid var(--vex-accent,rgba(255,92,108,.55));" +
      "border-radius:999px;padding:3px 10px;font:600 10px system-ui,sans-serif";
    let histOpen = !window.__vexPanel && opts.history !== false;
    function renderHistory() {
      histEl.style.display = histOpen ? "block" : "none";
      const ul = histEl.querySelector("[data-vex-lines]");
      ul.innerHTML = "";
      if (!history.length) {
        const li = document.createElement("li"); li.textContent = "No lines yet.";
        li.style.opacity = ".6"; ul.appendChild(li); return;
      }
      history.slice(-8).forEach((h) => {
        const li = document.createElement("li");
        const time = new Date(h.at).toLocaleTimeString([], { hour12: false });
        li.innerHTML = '<span style="opacity:.55"></span> <span></span>';
        li.children[0].textContent = time;
        li.children[1].textContent = h.text;
        if (h.kind && h.kind !== "say") li.children[1].style.opacity = ".85";
        ul.appendChild(li);
      });
      ul.scrollTop = ul.scrollHeight;
    }
    histToggle.addEventListener("click", () => { histOpen = !histOpen; renderHistory(); });
    histEl.querySelector("[data-vex-clear]").addEventListener("click", () => {
      history.length = 0; renderHistory();
    });
    if (opts.history !== false) { container.appendChild(histEl); container.appendChild(histToggle); }
    renderHistory();

    let bubbleTimer = 0;
    function say(text, ms, kind) {
      if (!text) { bubble.style.opacity = "0"; return; }
      bubble.textContent = text;
      bubble.style.opacity = "1"; bubble.style.transform = "translateX(-50%) scale(1)";
      clearTimeout(bubbleTimer);
      bubbleTimer = setTimeout(() => { bubble.style.opacity = "0"; }, ms || 4200);
      history.push({ text: String(text), at: Date.now(), kind: kind || "say" });
      if (history.length > 30) history.splice(0, history.length - 30);
      renderHistory();
    }

    const STATES = {
      idle:      { glow: 0.5,  brow: 0,     aura: 0xff4455, speed: 1,   ring: 0xff2a3c, tilt: 0,     lean: 0,     eyeY: 1,    mouth: 0 },
      listening: { glow: 0.95, brow: 0.5,   aura: 0xff6680, speed: 1.6, ring: 0xff5c6c, tilt: 0.13,  lean: 0.05,  eyeY: 1.12, mouth: 0.15 },
      thinking:  { glow: 0.7,  brow: -0.4,  aura: 0x9a6bff, speed: 0.6, ring: 0x8b5cf6, tilt: -0.09, lean: -0.02, eyeY: 0.74, mouth: 0 },
      speaking:  { glow: 0.8,  brow: 0.15,  aura: 0xff4455, speed: 1.3, ring: 0xff2a3c, tilt: 0.04,  lean: 0.03,  eyeY: 1,    mouth: 1 },
      tool:      { glow: 0.9,  brow: -0.5,  aura: 0xff8a3c, speed: 2.4, ring: 0xff7a1e, tilt: 0,     lean: 0.07,  eyeY: 0.9,  mouth: 0.25 },
      approval:  { glow: 1.0,  brow: 0.65,  aura: 0xffc44d, speed: 0.8, ring: 0xfbbf24, tilt: 0.17,  lean: 0.11,  eyeY: 1.2,  mouth: 0.3 },
      error:     { glow: 0.3,  brow: -0.7,  aura: 0x7a3040, speed: 0.35, ring: 0x8f2436, tilt: -0.12, lean: -0.05, eyeY: 0.58, mouth: 0.1 },
      pilot:     { glow: 1.1,  brow: -0.6,  aura: 0xff1e38, speed: 2.0, ring: 0xff0033, tilt: 0,     lean: 0.09,  eyeY: 0.95, mouth: 0.2 },
    };

    /* ---------- generated Vex (Hunyuan3D-2 shape + Paint texture on
       Kaggle 2xT4, decimated with UVs preserved; static mesh, no rig) -- */
    const genGroup = new THREE.Group(); genGroup.visible = false; scene.add(genGroup);
    let genMesh = null;
    function parseGLB(b64) {
      const bin = atob(b64); const buf = new ArrayBuffer(bin.length);
      const u8 = new Uint8Array(buf);
      for (let i = 0; i < bin.length; i++) u8[i] = bin.charCodeAt(i);
      const dv = new DataView(buf);
      const jsonLen = dv.getUint32(12, true);
      const gltf = JSON.parse(new TextDecoder().decode(u8.subarray(20, 20 + jsonLen)));
      let off = 20 + jsonLen; const binLen = dv.getUint32(off, true);
      const binOff = off + 8;
      const prim = gltf.meshes[0].primitives[0];
      function acc(idx) {
        const a = gltf.accessors[idx], bv = gltf.bufferViews[a.bufferView];
        const start = binOff + (bv.byteOffset || 0) + (a.byteOffset || 0);
        const nComp = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[a.type];
        const types = { 5126: Float32Array, 5123: Uint16Array, 5125: Uint32Array, 5121: Uint8Array };
        const Type = types[a.componentType];
        const stride = bv.byteStride || 0;
        if (!stride || stride === nComp * Type.BYTES_PER_ELEMENT)
          return new Type(buf, start, a.count * nComp);
        // interleaved attributes (gltf-transform output): deinterleave
        const out = new Type(a.count * nComp);
        const dv2 = new DataView(buf);
        const get = { 5126: "getFloat32", 5123: "getUint16", 5125: "getUint32", 5121: "getUint8" }[a.componentType];
        for (let i = 0; i < a.count; i++)
          for (let c = 0; c < nComp; c++)
            out[i * nComp + c] = dv2[get](start + i * stride + c * Type.BYTES_PER_ELEMENT, true);
        return out;
      }
      const geo = new THREE.BufferGeometry();
      geo.setAttribute("position", new THREE.BufferAttribute(acc(prim.attributes.POSITION), 3));
      if (prim.attributes.NORMAL !== undefined)
        geo.setAttribute("normal", new THREE.BufferAttribute(acc(prim.attributes.NORMAL), 3));
      if (prim.attributes.COLOR_0 !== undefined) {
        const c = acc(prim.attributes.COLOR_0);
        const n = c.length / (c instanceof Uint8Array ? 4 : 3);
        const col = new Float32Array(n * 3);
        for (let i = 0; i < n; i++) {
          const s = c instanceof Uint8Array ? 4 : 3, d = c instanceof Uint8Array ? 255 : 1;
          col[i*3] = c[i*s]/d; col[i*3+1] = c[i*s+1]/d; col[i*3+2] = c[i*s+2]/d;
        }
        geo.setAttribute("color", new THREE.BufferAttribute(col, 3));
      }
      if (prim.attributes.TEXCOORD_0 !== undefined)
        geo.setAttribute("uv", new THREE.BufferAttribute(acc(prim.attributes.TEXCOORD_0), 2));
      if (prim.indices !== undefined) geo.setIndex(new THREE.BufferAttribute(acc(prim.indices), 1));
      if (!geo.attributes.normal) geo.computeVertexNormals();
      // embedded baseColor texture (Paint): glTF UV origin is top-left,
      // so flipY must stay false; colour texture is sRGB.
      const mat = prim.material !== undefined ? gltf.materials[prim.material] : null;
      const texIdx = mat && mat.pbrMetallicRoughness &&
        mat.pbrMetallicRoughness.baseColorTexture
        ? mat.pbrMetallicRoughness.baseColorTexture.index : null;
      if (texIdx !== null && gltf.textures && gltf.images) {
        const img = gltf.images[gltf.textures[texIdx].source];
        const bv = gltf.bufferViews[img.bufferView];
        const start = binOff + (bv.byteOffset || 0);
        const blob = new Blob([u8.subarray(start, start + bv.byteLength)],
          { type: img.mimeType || "image/png" });
        const tex = new THREE.TextureLoader().load(URL.createObjectURL(blob));
        tex.flipY = false;
        tex.colorSpace = THREE.SRGBColorSpace;
        tex.anisotropy = 16;
        geo.userData.map = tex;
      }
      // v3.1: derived bump stored in normalTexture slot, read as bumpMap
      const bumpIdx = mat && mat.normalTexture ? mat.normalTexture.index : null;
      if (bumpIdx !== null && gltf.textures && gltf.images) {
        const img = gltf.images[gltf.textures[bumpIdx].source];
        const bv = gltf.bufferViews[img.bufferView];
        const start = binOff + (bv.byteOffset || 0);
        const blob = new Blob([u8.subarray(start, start + bv.byteLength)],
          { type: img.mimeType || "image/jpeg" });
        const tex = new THREE.TextureLoader().load(URL.createObjectURL(blob));
        tex.flipY = false; tex.anisotropy = 16;
        geo.userData.bump = tex;
      }
      return geo;
    }
    let useGenerated = false;
    function setModel(name) {
      useGenerated = name === "generated" && !!genMesh;
      genGroup.visible = useGenerated;
      root.visible = !useGenerated;
      formaGroup.visible = !useGenerated;
      if (camP && camP.length === 6) { camera.position.set(camP[0], camP[1], camP[2]); camera.lookAt(camP[3], camP[4], camP[5]); }
      else if (faceClose && useGenerated) { camera.position.set(0.08, 1.63, 0.92); camera.lookAt(0, 1.60, 0); }
      else if (!faceClose) { camera.position.z = useGenerated ? 3.32 : 3.15; camera.position.y = useGenerated ? 1.02 : 1.22; camera.lookAt(0, useGenerated ? 0.92 : 0.96, 0); }
      return useGenerated ? "generated" : "procedural";
    }
    try {
      if (window.__VEX_MODEL_B64) {
        const geo = parseGLB(window.__VEX_MODEL_B64);
        // v3.1 fake AO: darken downward/crevice-facing verts (multiplies map)
        if (geo.userData.map && geo.attributes.normal && !geo.attributes.color) {
          const n = geo.attributes.normal, col = new Float32Array(n.count * 3);
          for (let i = 0; i < n.count; i++) {
            const ao = 0.78 + 0.22 * Math.max(0, n.getY(i)) + 0.06 * Math.abs(n.getZ(i));
            col[i*3] = col[i*3+1] = col[i*3+2] = Math.min(1, ao);
          }
          geo.setAttribute("color", new THREE.BufferAttribute(col, 3));
        }
        genMesh = new THREE.Mesh(geo, new THREE.MeshStandardMaterial(geo.userData.map
          ? { map: geo.userData.map, bumpMap: geo.userData.bump || null, bumpScale: 0.22,
              vertexColors: true, roughness: 0.74, metalness: 0.0, envMapIntensity: 0.55 }
          : { vertexColors: true, roughness: 0.48, metalness: 0.06 }));
        genMesh.castShadow = true;
        // clear-face v2.3.0: texture eyes visible, no overlay eyes
        genMesh.scale.setScalar(0.95); genMesh.position.y = 0.86;
        genGroup.add(genMesh);
        const key2 = new THREE.DirectionalLight(0xffffff, 3.4);
        key2.position.set(-2.0, 2.2, 2.6); // v3.1 cross key: dress/finger shade genGroup.add(key2);
        if (!/[?&]model=procedural/.test(location.search)) setModel("generated");
      }
    } catch (e) { genMesh = null; }

    /* ---------- skins: colour tints, same outfit geometry ----------
       tint multiplies the generated model's texture (and the procedural
       coat/cape maps); accent drives aura particles, rim light, glow
       sprites, gem, bubble/history border and the backdrop gradient. */
    const SKINS = {
      crimson: { label: "Crimson", tint: 0xffffff, accent: 0xff2a3c, aura: 0xff4455,
        accentCss: "#ff5c6c", glow: ["rgba(255,90,100,0.95)", "rgba(255,42,60,0.35)"],
        backdrop: ["rgba(255,120,140,.30)", "rgba(180,140,255,.28)", "rgba(70,45,110,.55)"] },
      violet: { label: "Violet", tint: 0xd8bfff, accent: 0x8b5cf6, aura: 0xa78bfa,
        accentCss: "#a78bfa", glow: ["rgba(196,165,255,0.95)", "rgba(139,92,246,0.35)"],
        backdrop: ["rgba(167,139,250,.34)", "rgba(124,58,237,.30)", "rgba(43,16,85,.60)"] },
      emerald: { label: "Emerald", tint: 0xb8f4cf, accent: 0x10b981, aura: 0x34d399,
        accentCss: "#34d399", glow: ["rgba(110,255,190,0.95)", "rgba(16,185,129,0.35)"],
        backdrop: ["rgba(52,211,153,.30)", "rgba(13,148,136,.28)", "rgba(6,50,42,.60)"] },
      gold: { label: "Gold", tint: 0xffe1a0, accent: 0xf59e0b, aura: 0xfbbf24,
        accentCss: "#fbbf24", glow: ["rgba(255,220,130,0.95)", "rgba(245,158,11,0.35)"],
        backdrop: ["rgba(251,191,36,.30)", "rgba(217,119,6,.26)", "rgba(69,39,6,.60)"] },
      frost: { label: "Frost", tint: 0xc4e8ff, accent: 0x38bdf8, aura: 0x7dd3fc,
        accentCss: "#7dd3fc", glow: ["rgba(190,235,255,0.95)", "rgba(56,189,248,0.35)"],
        backdrop: ["rgba(125,211,252,.32)", "rgba(59,130,246,.28)", "rgba(10,35,70,.60)"] },
    };
    /* ---------- emotes: whole-body motion + aura/light ----------
       The generated model is static/unrigged: no limb rig, no lip-sync.
       Procedural fallback additionally raises its arms / moves brows. */
    const EMOTES = {
      wave:      { label: "Wave",      ms: 2200, color: 0x38bdf8, line: "Well, hello, mortal." },
      laugh:     { label: "Laugh",     ms: 2400, color: 0xfbbf24, line: "Ha! Delicious." },
      angry:     { label: "Angry",     ms: 2000, color: 0xff3b1e, line: "You dare?" },
      celebrate: { label: "Celebrate", ms: 2600, color: 0xe879f9, line: "Victory is mine." },
      sleep:     { label: "Sleep",     ms: 4200, color: 0x6366f1, line: "Zzz... five more centuries." },
    };
    let skin = "crimson", activeEmote = null, emoteStart = 0;
    let state = "idle", cfg = STATES.idle, reduced = false;

    function refreshColors() {
      if (activeEmote) { // emote colour wins while it plays
        pMat.color.setHex(EMOTES[activeEmote].color);
        rim.color.setHex(EMOTES[activeEmote].color);
        return;
      }
      // skin is the base; the state colour tints it (more when not idle)
      const mix = state === "idle" ? 0.15 : 0.45;
      pMat.color.setHex(SKINS[skin].aura).lerp(new THREE.Color(cfg.aura), mix);
      rim.color.setHex(SKINS[skin].accent).lerp(new THREE.Color(cfg.ring), mix);
    }
    function setSkin(name) {
      name = String(name || "").toLowerCase();
      if (!SKINS[name]) return skin;
      skin = name;
      const s = SKINS[skin];
      if (genMesh) genMesh.material.color.setHex(s.tint);
      coatMat.color.setHex(s.tint); capeMat.color.setHex(s.tint);
      trimMat.color.setHex(s.accent);
      gem.material.color.setHex(s.accent); gem.material.emissive.setHex(s.accent);
      const tex = glowTexture(s.glow[0], s.glow[1]);
      [ringGlow, gemGlow, eyeL.glow, eyeR.glow].forEach((g) => { g.material.map = tex; g.material.needsUpdate = true; });
      pMat.map = tex; pMat.needsUpdate = true;
      halo.material.map = glowTexture(s.glow[0].replace("0.95", "0.45"),
        s.glow[1].replace("0.35", "0.14"));
      halo.material.color.setHex(0xffffff); halo.material.needsUpdate = true;
      container.style.background = "radial-gradient(460px 460px at 50% 42%," +
        s.backdrop[0] + "," + s.backdrop[1] + " 55%," + s.backdrop[2] + ")";
      container.style.setProperty("--vex-accent", s.accentCss);
      container.dataset.vexSkin = skin;
      bubble.style.borderColor = s.accentCss;
      try { localStorage.setItem("vex-skin", skin); } catch (e) { /* private mode */ }
      refreshColors();
      return skin;
    }
    function emote(name) {
      name = String(name || "").toLowerCase();
      if (!EMOTES[name]) return null;
      activeEmote = name; emoteStart = performance.now();
      refreshColors();
      say(EMOTES[name].line, Math.min(EMOTES[name].ms, 3400), "emote");
      return name;
    }
    // restore last skin (query ?skin= in the boot script overrides after)
    try {
      const saved = localStorage.getItem("vex-skin");
      if (saved && SKINS[saved]) setSkin(saved); else setSkin("crimson");
    } catch (e) { setSkin("crimson"); }

    function setState(name, bubbleText) {
      if (!STATES[name]) name = "idle";
      state = name; cfg = STATES[name];
      [eyeL, eyeR].forEach((e) => { e.glow.material.opacity = cfg.glow; e.ret.visible = name === "pilot"; });
      refreshColors();
      if (bubbleText) say(bubbleText, undefined, "state");
    }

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
    const genBase = { x: 0, y: 0, z: 0 }; // mouse/state rotation, emote adds on top
    let blinkAt = 1.6, blinkPhase = -1, raf = 0, lastFrame = 0;
    const lerp = (a, b, t) => a + (b - a) * t;
    function animate(now) {
      raf = requestAnimationFrame(animate);
      if (now - lastFrame < 33 && state === "idle" && !activeEmote) return; // fps cap idle (pet-friendly)
      lastFrame = now;
      const t = clock.getElapsedTime();
      const motion = reduced ? 0 : 1;
      /* emote pose: whole-body offsets (static model, no rig/lip-sync) */
      const em = { x: 0, y: 0, rx: 0, ry: 0, rz: 0, sx: 1, sy: 1,
        armL: 0, armR: 0, brow: 0, eye: 1, light: 1, speed: 1 };
      if (activeEmote) {
        const dur = EMOTES[activeEmote].ms, p = (now - emoteStart) / dur;
        if (p >= 1) { activeEmote = null; refreshColors(); }
        else {
          const env = Math.sin(Math.PI * Math.min(1, p)); // ease in/out
          const amp = reduced ? 0.15 : 1;
          if (activeEmote === "wave") {
            em.rz = Math.sin(t * 7) * 0.13 * env * amp;
            em.ry = Math.sin(t * 7) * 0.16 * env * amp;
            em.y = Math.abs(Math.sin(t * 6)) * 0.03 * env * amp;
            em.armR = (-2.45 + Math.sin(t * 13) * 0.38) * env * amp; // procedural only
            em.light = 1.25;
          } else if (activeEmote === "laugh") {
            const bounce = Math.abs(Math.sin(t * 11));
            em.y = bounce * 0.045 * env * amp;
            em.rx = (Math.sin(t * 11) * 0.07 - 0.04) * env * amp;
            em.rz = Math.sin(t * 5.5) * 0.05 * env * amp;
            em.sy = 1 - bounce * 0.03 * env * amp; em.sx = 1 + bounce * 0.02 * env * amp;
            em.brow = 0.3 * env; em.eye = 1 - 0.35 * env; em.light = 1.35; em.speed = 1.6;
          } else if (activeEmote === "angry") {
            em.x = Math.sin(t * 55) * 0.012 * env * amp;
            em.rz = Math.sin(t * 47) * 0.022 * env * amp;
            em.rx = 0.10 * env * amp; // lean in
            em.sx = em.sy = 1 + 0.03 * env * amp;
            em.brow = -0.8 * env; em.eye = 1 - 0.3 * env; em.light = 1.7; em.speed = 2.2;
          } else if (activeEmote === "celebrate") {
            em.y = Math.abs(Math.sin(p * Math.PI * 3)) * 0.16 * amp; // 3 hops
            em.ry = p * Math.PI * 2 * amp;                            // full spin, lands facing front
            em.sx = em.sy = 1 + Math.sin(p * Math.PI * 6) * 0.02 * amp;
            em.armL = 2.6 * env * amp; em.armR = -2.6 * env * amp;   // procedural only
            em.brow = 0.4 * env; em.light = 1.6; em.speed = 2.4;
          } else if (activeEmote === "sleep") {
            const ramp = Math.min(1, p * 4, (1 - p) * 4);
            em.rz = (0.16 + Math.sin(t * 0.9) * 0.03) * ramp * amp;
            em.rx = 0.08 * ramp * amp; em.y = -0.03 * ramp * amp;
            em.eye = 1 - 0.92 * ramp; em.light = 1 - 0.55 * ramp; em.speed = 0.25;
          }
        }
      }
      rim.intensity = 14 * em.light;
      root.position.y = Math.sin(t * 1.6) * 0.012 * motion + em.y;   // hover float
      root.position.x = em.x;
      root.rotation.set(em.rx, em.ry, em.rz);
      root.scale.set(em.sx, em.sy, 1);
      if (useGenerated) { // static mesh: whole-body motion, no fake lip-sync
        const talk = state === "speaking" ? Math.abs(Math.sin(t * 9.5)) * 0.02 : 0;
        genGroup.position.y = Math.sin(t * 1.6) * 0.014 * motion + talk * motion + em.y;
        genGroup.position.x = em.x;
        genBase.y = lerp(genBase.y, mx * 0.38, 0.06);
        genBase.x = lerp(genBase.x, cfg.lean * 0.7 + my * 0.06, 0.06);
        genBase.z = lerp(genBase.z, cfg.tilt * 0.55 + Math.sin(t * 1.2) * 0.012 * motion, 0.06);
        genGroup.rotation.set(genBase.x + em.rx, genBase.y + em.ry, genBase.z + em.rz);
        const br = 1 + Math.sin(t * 2.2) * 0.005 * motion;
        genGroup.scale.set(em.sx, br * em.sy, 1);
      }
      body.scale.y = 1 + Math.sin(t * 2.2) * 0.006 * motion;          // breathing
      formaGroup.position.y = root.position.y;
      formaGroup.position.x = em.x;
      formaGroup.rotation.set(em.rx, em.ry, em.rz);
      const shake = state === "error" ? Math.sin(t * 22) * 0.04 : 0;
      head.rotation.y = lerp(head.rotation.y, mx * 0.42 + shake, 0.07);
      head.rotation.x = lerp(head.rotation.x, my * 0.18 + cfg.lean, 0.07);
      head.rotation.z = lerp(head.rotation.z, cfg.tilt + Math.sin(t * 1.2) * 0.02 * motion, 0.06);
      const dart = (state === "tool" || state === "pilot") ? Math.sin(t * 7.3) * 0.006 : 0;
      const lookY = state === "thinking" ? 0.005 : -my * 0.004;
      [eyeL, eyeR].forEach((e) => {
        e.iris.position.x = mx * 0.006 + dart; e.pupil.position.x = mx * 0.0065 + dart;
        e.iris.position.y = lookY; e.pupil.position.y = lookY;
        e.brow.position.y = 0.012 + (cfg.brow + em.brow) * 0.008;
        e.brow.rotation.z = (cfg.brow + em.brow) * -0.18 * (e === eyeL ? -1 : 1);
      });
      if (t > blinkAt && blinkPhase < 0) blinkPhase = 0;
      let blinkY = 1;
      if (blinkPhase >= 0) {
        blinkPhase += 0.13;
        blinkY = Math.max(0.05, Math.abs(Math.cos(blinkPhase * Math.PI)));
        if (blinkPhase >= 1) { blinkPhase = -1; blinkAt = t + 1.9 + Math.random() * 2.6; }
      }
      [eyeL, eyeR].forEach((e) => { e.eye.scale.y = cfg.eyeY * blinkY * em.eye; });
      let open = 0.14;
      if (cfg.mouth > 0) {
        const n = Math.abs(Math.sin(t * 13.7) * 0.6 + Math.sin(t * 23.1 + 1.3) * 0.4);
        open = 0.14 + cfg.mouth * n * 1.05;
      }
      mouthInner.scale.y = lerp(mouthInner.scale.y, open, 0.55);
      tongue.visible = open > 0.7;
      lowerLip.position.y = -0.009 - open * 0.008;
      const gest = state === "tool" ? Math.sin(t * 9) * 0.35
        : state === "speaking" ? Math.sin(t * 4.2) * 0.16 : Math.sin(t * 1.6) * 0.05;
      arms[0].rotation.z = 0.10 + gest * motion + em.armL;
      arms[1].rotation.z = -0.10 - gest * motion + em.armR;
      arms[0].rotation.x = Math.sin(t * 1.6) * 0.04 * motion;
      arms[1].rotation.x = -Math.sin(t * 1.6) * 0.04 * motion;
      hairCards.forEach((c, i) => {
        c.rotation.x += Math.sin(t * 2.0 + i * 1.31) * 0.00045 * motion;
      });
      const pos = capeGeo.attributes.position;
      for (let i = 0; i < pos.count; i++) {
        const bx = capeBase[i * 3], by = capeBase[i * 3 + 1];
        const sway = (0.62 - by) * 0.10;
        pos.setZ(i, Math.sin(t * 2.2 + bx * 6 + by * 3.4) * sway * motion
          + (state === "pilot" ? (0.62 - by) * 0.16 : 0));
      }
      pos.needsUpdate = true; capeGeo.computeVertexNormals();
      const pulse = 1 + Math.sin(t * (state === "listening" ? 7 : 3.2)) * 0.14;
      gem.scale.setScalar(pulse); gem.rotation.y = t * 1.4;
      gemGlow.material.opacity = 0.6 + Math.sin(t * 3.2) * 0.25;
      halo.material.opacity = (0.65 + Math.sin(t * 1.7) * 0.16) * (activeEmote ? em.light : 1);
      for (let i = 0; i < P; i++) {
        const s = pSeed[i];
        s.y += 0.0022 * s.s * cfg.speed * em.speed * (reduced ? 0.15 : 1);
        if (s.y > 1.95) s.y = 0;
        const a = s.a + t * 0.5 * cfg.speed * motion;
        pPos[i * 3] = Math.cos(a) * s.r;
        pPos[i * 3 + 1] = s.y;
        pPos[i * 3 + 2] = Math.sin(a) * s.r - 0.05;
      }
      pGeo.attributes.position.needsUpdate = true;
      renderer.render(scene, camera);
    }
    requestAnimationFrame(animate);
    setState("idle");
    return {
      setState, say, setModel, emote, setSkin,
      getState() { return state; },
      getEmote() { return activeEmote; },
      getSkin() { return skin; },
      skins: Object.keys(SKINS), emotes: Object.keys(EMOTES),
      getHistory() { return history.map((h) => ({ ...h })); },
      clearHistory() { history.length = 0; renderHistory(); },
      getModel() { return useGenerated ? "generated" : "procedural"; },
      setReducedMotion(v) { reduced = !!v; },
      dispose() { cancelAnimationFrame(raf); renderer.dispose(); container.removeChild(renderer.domElement); },
      renderer, scene, camera,
    };
  }
  window.initVex = initVex;
})();
