/**
 * A document turns light or dark in a wave: a picture of the old look lies over the new one and is wiped away
 * from top to bottom. Browsers that cannot do that show the new look at once.
 *
 * Swift: AppearanceSweep.swift
 */

/** In milliseconds. */
const DURATION = 320;
/** The soft edge of the wave, as a share of the height that it goes over. */
const EDGE = 0.35;
/** WebKitGTK shows the picture some frames later than it says. Without this pause, the new look would flash up before. */
const PAINT = 50;
/** The old look stays this long at most while the new one is drawn, in milliseconds. */
const LIMIT = 400;
/** Whoever does this wants to see the document now. */
const HURRIES = ["pointerdown", "wheel", "keydown", "resize"];

let isChanging = false;
/** The wave on the screen. */
let current;

const pause = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));

/** Runs `change`, which returns a promise, and lets the new look arrive in all of `places`. */
export function wave(places, change) {
  const areas = places.map((place) => place.getBoundingClientRect()).filter(({ width, height }) => width * height > 0);
  const isPlain = areas.length === 0 || document.hidden || matchMedia("(prefers-reduced-motion: reduce)").matches;
  // A change that comes with another one goes with the wave of that.
  if (isChanging || isPlain || !document.startViewTransition) {
    change();
    return;
  }
  current?.end();
  sweep(areas, change).catch(console.error);
}

async function sweep(areas, change) {
  const { style } = document.documentElement;
  const transition = document.startViewTransition(() => {
    // The browser would show a picture of the new look as well. The window itself does for that.
    if (current === wave) style.viewTransitionName = "none";
  });
  const wave = {
    end() {
      if (current !== wave) return;
      current = undefined;
      transition.skipTransition();
      style.viewTransitionName = "";
      for (const event of HURRIES) removeEventListener(event, wave.end, { capture: true });
    },
  };
  current = wave;
  transition.finished.finally(wave.end);
  // A window that is not drawn at the moment would wait for its next picture.
  const isCovered = await Promise.race([transition.ready.then(() => true, () => false), pause(LIMIT)]);
  if (!isCovered) wave.end();
  const parts = current === wave ? cover(areas) : [];
  if (parts.length > 0) {
    for (const event of HURRIES) addEventListener(event, wave.end, { capture: true, passive: true });
    await pause(PAINT);
  }
  isChanging = true;
  try {
    await Promise.race([change(), pause(LIMIT)]);
    await pause(0);
  } finally {
    isChanging = false;
    if (current === wave) for (const part of parts) part.play();
  }
}

/** Gets the picture ready. Only its place and that of its mask change later, which is little work for the browser. */
function cover(areas) {
  const root = document.documentElement;
  const [top, left] = ["top", "left"].map((side) => Math.min(...areas.map((area) => area[side])));
  const [bottom, right] = ["bottom", "right"].map((side) => Math.max(...areas.map((area) => area[side])));
  const band = (bottom - top) * EDGE;
  // Everything else in the window has its new look at once.
  root.style.setProperty("--wave-area", `inset(${top}px ${innerWidth - right}px ${innerHeight - bottom}px ${left}px)`);
  root.style.setProperty("--wave-edge", `${band}px`);
  const move = (part, from, to) => {
    const frames = [from, to].map((y) => ({ transform: `translateY(${y}px)` }));
    const pseudoElement = `::view-transition-${part}(root)`;
    const animation = root.animate(frames, { duration: DURATION, easing: "ease-in-out", fill: "both", pseudoElement });
    animation.pause();
    return animation;
  };
  return [move("image-pair", top - band, bottom), move("old", band - top, -bottom)];
}

/** Waits until all of these pictures can be drawn, but not forever. */
export async function fetched(addresses) {
  const pictures = addresses.map((address) => Object.assign(new Image(), { src: address }).decode());
  await Promise.race([Promise.allSettled(pictures), pause(LIMIT)]);
}

/** Waits until all of these pictures are shown in `place`, but not forever. */
export async function arrived(place, addresses) {
  const isThere = (address) => place.querySelector(`img[src="${CSS.escape(address)}"]`)?.complete;
  for (const start = performance.now(); performance.now() - start < LIMIT; await pause(8)) {
    if (addresses.every(isThere)) return;
  }
}
