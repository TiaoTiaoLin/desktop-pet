const HUES = ["var(--frost)", "var(--cherry)", "var(--stem)", "#F6D24A", "#8EC9F0", "var(--cream)"];

/** Shakes sprinkles out of a point. They fly in arcs and fall under gravity. */
export function sprinkle(layer: HTMLElement | null, x: number, y: number, n = 16) {
  if (!layer || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const box = layer.getBoundingClientRect();
  for (let i = 0; i < n; i++) {
    const el = document.createElement("i");
    el.className = "pc-spr";
    el.style.background = HUES[i % HUES.length];
    el.style.left = `${x - box.left}px`;
    el.style.top = `${y - box.top}px`;
    layer.append(el);
    const a = -Math.PI / 2 + (Math.random() - 0.5) * 2.4;
    const sp = 260 + Math.random() * 260;
    const vx = Math.cos(a) * sp, vy = Math.sin(a) * sp, g = 1400;
    const rot0 = Math.random() * 360, spin = (Math.random() - 0.5) * 900;
    const dur = 750 + Math.random() * 350;
    const frames: Keyframe[] = [];
    for (let k = 0; k <= 10; k++) {
      const t = (k / 10) * (dur / 1000);
      frames.push({
        transform: `translate(${vx * t}px, ${vy * t + (g * t * t) / 2}px) rotate(${rot0 + spin * t}deg)`,
        opacity: k > 7 ? String(1 - (k - 7) / 3) : "1",
      });
    }
    el.animate(frames, { duration: dur, easing: "linear" }).finished.then(() => el.remove(), () => el.remove());
  }
}
