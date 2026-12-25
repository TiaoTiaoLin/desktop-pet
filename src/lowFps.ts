/**
 * Plays the page's CSS animations and transitions at a low frame rate.
 *
 * Mochi's animations are slow and sleepy, but the webview would otherwise
 * repaint the SVG 60 times a second in a transparent window, which kept
 * about half a CPU core busy. Here every animation is paused (so the browser
 * schedules no frames for it) and stepped by hand a few times a second.
 *
 * With `endlessOnly`, only animations that loop forever are stepped. With
 * `background`, a window without focus steps only twice a second.
 *
 * Anything inside an element matching `hold` keeps still: pausing by hand
 * overrides the CSS `animation-play-state`, so it's checked here.
 *
 * Returns a function that stops the stepping.
 */
export function lowFpsAnimations(fps: number, { endlessOnly = false, background = false, hold = "" } = {}): () => void {
  // When each animation started, on the performance.now() clock.
  const starts = new WeakMap<Animation, number>();
  let frame = 0;
  const step = () => {
    frame += 1;
    // A hidden window draws nothing; with `background`, a window you're not
    // using (the journal behind your browser) steps only twice a second.
    if (document.hidden) return;
    if (background && !document.hasFocus() && frame % Math.max(1, Math.round(fps / 2)) !== 0) return;
    const now = performance.now();
    for (const a of document.getAnimations()) {
      // Windows you click around in keep short effects (hovers, page
      // changes) smooth, and step only what loops forever.
      if (endlessOnly && a.effect?.getTiming().iterations !== Infinity) continue;
      let start = starts.get(a);
      if (start === undefined) {
        start = now - Number(a.currentTime ?? 0);
        starts.set(a, start);
        a.pause();
      }
      if (hold && a.effect instanceof KeyframeEffect && a.effect.target?.closest(hold)) {
        // Carry on from here once it's let go.
        starts.set(a, now - Number(a.currentTime ?? 0));
        continue;
      }
      a.currentTime = now - start;
    }
  };
  const timer = setInterval(step, 1000 / fps);
  return () => clearInterval(timer);
}
