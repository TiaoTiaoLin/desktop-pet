/**
 * Plays the page's CSS animations and transitions at a low frame rate.
 *
 * Mochi's animations are slow and sleepy, but the webview would otherwise
 * repaint the SVG 60 times a second in a transparent window, which kept
 * about half a CPU core busy. Here every animation is paused (so the browser
 * schedules no frames for it) and stepped by hand a few times a second.
 *
 * Returns a function that stops the stepping.
 */
export function lowFpsAnimations(fps: number): () => void {
  // When each animation started, on the performance.now() clock.
  const starts = new WeakMap<Animation, number>();
  const step = () => {
    const now = performance.now();
    for (const a of document.getAnimations()) {
      let start = starts.get(a);
      if (start === undefined) {
        start = now - Number(a.currentTime ?? 0);
        starts.set(a, start);
        a.pause();
      }
      a.currentTime = now - start;
    }
  };
  const timer = setInterval(step, 1000 / fps);
  return () => clearInterval(timer);
}
