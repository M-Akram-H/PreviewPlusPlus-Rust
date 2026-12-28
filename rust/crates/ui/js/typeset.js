// Puts rendered notes on the page, with their math and diagrams.
//
// MathJax and Mermaid are large, so each is loaded the first time a note needs it.

const scripts = new Map();

function load(path) {
  // A preview for file managers has them in the page.
  if (document.querySelector(`script[data-path="${path}"]`)) return Promise.resolve();
  if (!scripts.has(path)) {
    scripts.set(path, new Promise((resolve, reject) => {
      const script = document.createElement("script");
      script.src = path;
      script.onload = resolve;
      script.onerror = () => reject(new Error(`${path} is missing`));
      document.head.append(script);
    }));
  }
  return scripts.get(path);
}

// Typing changes one formula at a time. The others come from here.
const formulas = new Map();
const pictures = new Map();
const MAX_KEPT = 2000;

function keep(cache, key, value) {
  if (cache.size > MAX_KEPT) cache.clear();
  cache.set(key, value);
  return value;
}

async function loadMathJax() {
  if (!window.MathJax) {
    window.MathJax = { startup: { typeset: false }, svg: { fontCache: "none" }, options: { enableMenu: false } };
  }
  await load("/vendor/mathjax-tex-svg.js");
  await window.MathJax.startup.promise;
  if (!document.getElementById("MJX-SVG-styles")) document.head.append(window.MathJax.svgStylesheet());
}

const keyOf = (source, display) => `${display}${source}`;

/** The picture of a formula, or nothing if that is impossible. It belongs to the cache, so the page gets a copy. */
async function pictureOf(source, display) {
  const key = keyOf(source, display);
  try {
    return formulas.get(key) ?? keep(formulas, key, await window.MathJax.tex2svgPromise(source, { display }));
  } catch (error) {
    console.error(error);
  }
}

// MathJax remembers the labels of all formulas it has seen, also of those from before a change.
// So those of a note are drawn together and from scratch, first the ones that give labels.
const GIVES_LABEL = /\\label\b/;
const MENTIONS_LABEL = /\\(?:eq)?ref\b/;
let labelled = Promise.resolve();

const isLabelled = (source) => GIVES_LABEL.test(source) || MENTIONS_LABEL.test(source);

/** Draws all formulas of a note that have to do with labels. */
function drawLabelled(all) {
  const isGiver = ({ source }) => GIVES_LABEL.test(source);
  const ordered = [...all.filter(isGiver), ...all.filter((formula) => !isGiver(formula))];
  const draw = async () => {
    window.MathJax.texReset();
    for (const { place, source, display } of ordered) {
      place.replaceChildren(await window.MathJax.tex2svgPromise(source, { display }));
    }
  };
  // One note after the other, so that they do not mix up their labels.
  labelled = labelled.then(draw).catch(console.error);
  return labelled;
}

// The picture of a formula has some fifty parts. A note with hundreds of them makes every key and every change of the
// tab slow. So out of view, a formula is light: it keeps its size, but gives up its parts until it comes near again.
const heavy = new WeakMap();
const watchers = new WeakMap();
// Where notes are scrolled. Everywhere else, such as on paper, all formulas are complete.
const SCROLLERS = ".writing, .reading";
// So many at once, as while typing, are drawn completely without looking where they are.
const FEW = 20;
// So many are drawn before a note is shown for the first time.
const FIRST = 60;
// So many that are out of view are put on the page together, because each time all lines after them move.
const TOGETHER = 100;
// So long after scrolling, what would make it jerk is done.
const REST = 400;

const scrollerOf = (element) => element.closest?.(SCROLLERS);
const isLight = (place) => place.firstElementChild?.dataset.light !== undefined;

/** Fills the drawing of a light formula. Nothing on the page moves for that, so it is quick enough while scrolling. */
function fill(place) {
  const drawing = isLight(place) && place.querySelector("svg");
  if (drawing && !drawing.firstChild) drawing.append(...heavy.get(place).querySelector("svg").cloneNode(true).childNodes);
}

/** Brings back the rest too, which is what screen readers read. */
function complete(place) {
  if (isLight(place)) place.replaceChildren(heavy.get(place).cloneNode(true));
}

function lighten(place) {
  const picture = heavy.get(place);
  const drawing = picture?.querySelector("svg");
  if (!drawing) return;
  const light = picture.cloneNode(false);
  light.dataset.light = "";
  light.append(drawing.cloneNode(false));
  place.replaceChildren(light);
}

/** Fills the formulas that come within a screen of the view. After scrolling, those that have left it become light. */
function watch(places, scroller) {
  if (!watchers.has(scroller)) {
    const moved = new Map();
    let resting;
    const rest = () => {
      clearTimeout(resting);
      if (moved.size > 0) resting = setTimeout(settle, REST);
    };
    const settle = () => {
      for (const [place, isNear] of moved) if (isLight(place) === isNear) (isNear ? complete : lighten)(place);
      moved.clear();
    };
    const look = (entries, watcher) => {
      // Nothing of a hidden tab is in view. It stays as it is, and is complete when it shows again.
      if (scroller.clientHeight === 0) return;
      for (const { target, isIntersecting } of entries) {
        moved.delete(target);
        if (!target.isConnected) {
          watcher.unobserve(target);
          continue;
        }
        if (isIntersecting) fill(target);
        if (isLight(target) === isIntersecting) moved.set(target, isIntersecting);
      }
      rest();
    };
    let top = scroller.scrollTop;
    const scrolled = () => {
      const way = Math.abs(scroller.scrollTop - top);
      top = scroller.scrollTop;
      // The watcher speaks up only after the next picture. After a jump, that would be one with holes.
      if (way > scroller.clientHeight) {
        const light = [...scroller.querySelectorAll("[data-light]")].map((picture) => picture.parentElement);
        near(light, scroller).forEach(fill);
      }
      rest();
    };
    scroller.addEventListener("scroll", scrolled, { passive: true });
    watchers.set(scroller, new IntersectionObserver(look, { root: scroller, rootMargin: "100% 0px" }));
  }
  for (const place of places) watchers.get(scroller).observe(place);
}

// Paper and the clipboard take what is on the page, also from out of view.
for (const event of ["beforeprint", "copy"]) {
  addEventListener(event, () => {
    for (const light of document.querySelectorAll(".reading [data-light]")) complete(light.parentElement);
  }, true);
}

/** Those of the places that are within a screen of the view. */
function near(places, scroller) {
  const view = scroller.getBoundingClientRect();
  return places.filter((place) => {
    const bounds = place.getBoundingClientRect();
    return bounds.bottom > view.top - view.height && bounds.top < view.bottom + view.height;
  });
}

/** Shows formulas completely. `drawn` are places and their pictures, which belong to the cache. */
function put(drawn, scroller) {
  for (const [place, picture] of drawn) {
    heavy.set(place, picture);
    place.replaceChildren(picture.cloneNode(true));
  }
  if (scroller) watch(drawn.map(([place]) => place), scroller);
}

/** Shows many formulas, of which most are out of view. What the reader looks at stays where it is. */
function putMany(drawn, scroller, isShown) {
  const places = drawn.map(([place]) => place);
  for (const [place, picture] of drawn) heavy.set(place, picture);
  if (!isShown) return places.forEach(lighten);
  const view = scroller.getBoundingClientRect();
  const middle = [view.left + view.width / 2, view.top + view.height / 2];
  const kept = scroller.scrollTop > 0 ? document.elementFromPoint(...middle) : null;
  const before = kept?.getBoundingClientRect().top;
  places.forEach(lighten);
  if (kept?.isConnected) scroller.scrollTop += kept.getBoundingClientRect().top - before;
  near(places, scroller).forEach(complete);
  watch(places, scroller);
}

// What a place shows or is about to show, because lists use their rows again for something else.
const shown = new WeakMap();
// For so many milliseconds the page may stand still to draw formulas.
const MAX_BUSY = 12;

/** Lets the page show what it has so far and take what was typed. */
const breathe = () => new Promise((resolve) => {
  requestAnimationFrame(() => setTimeout(resolve));
  // Covered windows get hardly any frames.
  setTimeout(resolve, 30);
});

/** All formulas below `root`. Their source is in `data-latex`, or it is their text until there is a picture. */
function formulasIn(root) {
  const found = [];
  for (const place of root.querySelectorAll(".math-inline, .math-display, [data-latex]")) {
    let { latex: source, inline } = place.dataset;
    let display = inline === undefined;
    if (source === undefined) {
      if (place.firstElementChild && !shown.has(place)) continue;
      ({ source, display } = shown.get(place)
        ?? { source: place.textContent, display: place.classList.contains("math-display") });
    }
    found.push({ place, source, display, key: keyOf(source, display) });
  }
  return found;
}

/** Draws one formula after the other. A page that is shown goes on in between. */
async function drawEach(left, isShown, together, show) {
  const ready = [];
  let start = performance.now();
  for (const formula of left) {
    if (isShown && performance.now() - start > MAX_BUSY) {
      if (ready.length >= together) show(ready.splice(0));
      await breathe();
      start = performance.now();
    }
    // It may be gone or have become something else in the meantime.
    const isWanted = () => (!isShown || formula.place.isConnected) && shown.get(formula.place) === formula;
    const picture = isWanted() && await pictureOf(formula.source, formula.display);
    if (picture && isWanted()) ready.push([formula.place, picture]);
  }
  show(ready);
}

/**
 * Draws the formulas below `root`. What was drawn before is there at once. A `scroller` shows only a part of them: these
 * come first, and the others do not hold up the page. If `root` is not on the page yet, only the first new ones are drawn.
 */
export async function drawFormulas(root, scroller = scrollerOf(root)) {
  const isShown = root.isConnected;
  const all = formulasIn(root);
  const changed = all.filter(({ place, key }) => shown.get(place)?.key !== key);
  const known = [];
  let left = [];
  for (const formula of changed.filter(({ source }) => !isLabelled(source))) {
    const picture = formulas.get(formula.key);
    if (picture) known.push([formula.place, picture]);
    else left.push(formula);
  }
  if (scroller && !isShown) left = left.slice(0, FIRST);
  for (const { place } of changed) {
    heavy.delete(place);
    if (place.dataset.latex !== undefined) place.replaceChildren();
  }
  const withLabels = changed.some(({ source }) => isLabelled(source)) ? all.filter(({ source }) => isLabelled(source)) : [];
  for (const formula of [...changed.filter(({ key }) => formulas.has(key)), ...withLabels, ...left]) {
    shown.set(formula.place, formula);
  }
  const few = (drawn) => put(drawn, scroller);
  const many = (drawn) => putMany(drawn, scroller, isShown);
  (scroller && known.length > FEW ? many : few)(known);
  if (withLabels.length + left.length === 0) return;
  if (isShown) await breathe();
  await loadMathJax();
  if (withLabels.length > 0) await drawLabelled(withLabels.filter(({ place }) => !isShown || place.isConnected));
  if (!scroller || !isShown || left.length <= FEW) return drawEach(left, isShown, 1, few);
  const first = new Set(near(left.map(({ place }) => place), scroller));
  await drawEach(left.filter(({ place }) => first.has(place)), isShown, 1, few);
  await drawEach(left.filter(({ place }) => !first.has(place)), isShown, TOGETHER, many);
}

/** Draws everything in the note editor that is not text. What was drawn before is there at once. */
export function dress(editor, dark) {
  for (const drawing of [drawFormulas(editor), drawDiagrams(editor, dark)]) {
    drawing.catch(console.error);
  }
}

let drawn = 0;

let isDark = false;

async function loadMermaid(dark) {
  isDark = dark;
  await load("/vendor/mermaid.min.js");
  useTheme(dark);
}

function useTheme(dark) {
  const theme = dark ? "dark" : "neutral";
  window.mermaid.initialize({ startOnLoad: false, securityLevel: "strict", suppressErrorRendering: true, theme });
}

let workshop;

/**
 * Where Mermaid puts a diagram while it draws. Without such a place it uses the page itself, and
 * the whole app jumps for every picture. It is as large as the window, but takes no room and is
 * not seen. Not `display: none`, because Mermaid measures its texts.
 */
function placeToDraw() {
  if (!workshop) {
    workshop = document.createElement("div");
    workshop.setAttribute("aria-hidden", "true");
    Object.assign(workshop.style, { position: "fixed", inset: "0", contain: "strict", visibility: "hidden" });
  }
  if (!workshop.isConnected) document.body.append(workshop);
  return workshop;
}

let drawing = Promise.resolve();

/**
 * The picture of a diagram. Throws if Mermaid does not understand it.
 *
 * Mermaid has one theme for everything it draws, but a light and a dark page can be there at the same
 * time. So each diagram waits for the one before it.
 */
async function diagramOf(source, dark) {
  const key = `${dark}${source}`;
  if (pictures.has(key)) return pictures.get(key);
  const picture = drawing.then(async () => {
    if (pictures.has(key)) return pictures.get(key);
    useTheme(dark);
    return keep(pictures, key, (await window.mermaid.render(`diagram-${++drawn}`, source, placeToDraw())).svg);
  });
  drawing = picture.catch(() => {});
  return picture;
}

/** Where Mermaid gave up: a line, counted from 1, or 0 if it does not say. */
function lineOf(error) {
  return error?.hash?.loc?.first_line ?? Number(/line (\d+)/.exec(error?.message)?.[1] ?? 0);
}

/** `null` if Mermaid understands a diagram. Otherwise the line at which it gave up, or 0. */
export async function judgeDiagram(source) {
  await loadMermaid(isDark);
  try {
    await window.mermaid.parse(source);
    // Some mistakes only show when it is drawn. The picture is kept, so nothing is done twice.
    await diagramOf(source, isDark);
    return null;
  } catch (error) {
    return lineOf(error);
  }
}

// Below the diagram that is being written, its last picture stays until there is a new one.
const lastPictures = new WeakMap();
const writing = new WeakMap();
// A new picture for every letter would be restless.
const WRITING_PAUSE = 250;
const SEARCH_PAUSE = 120;

// What the pictures in the note editor show, to draw them again when the page turns light or dark.
const drawings = new WeakMap();

async function drawBelow(root, place, dark) {
  const source = place.textContent;
  const figure = document.createElement("figure");
  figure.className = "diagram old";
  drawings.set(figure, { source, dark });
  figure.innerHTML = lastPictures.get(root) ?? "";
  place.replaceWith(figure);
  const turn = (writing.get(root) ?? 0) + 1;
  writing.set(root, turn);
  if (!pictures.has(`${dark}${source}`)) await new Promise((resolve) => setTimeout(resolve, WRITING_PAUSE));
  if (writing.get(root) !== turn) return;
  try {
    const svg = await diagramOf(source, dark);
    if (writing.get(root) !== turn) return;
    lastPictures.set(root, svg);
    figure.innerHTML = svg;
    figure.className = "diagram";
  } catch {
    // It is not finished. The bar at the lower edge says what is missing.
  }
}

/** The pictures that are there already change in place, so nothing moves. */
async function recolour(root, dark) {
  for (const figure of root.querySelectorAll("figure.diagram")) {
    const drawing = drawings.get(figure);
    if (!drawing || drawing.dark === dark) continue;
    drawing.dark = dark;
    const svg = await diagramOf(drawing.source, dark).catch(() => null);
    if (svg && drawing.dark === dark) figure.innerHTML = svg;
  }
}

async function drawDiagrams(root, dark) {
  recolour(root, dark).catch(console.error);
  const places = [...root.querySelectorAll("pre.diagram")];
  if (places.length === 0) return;
  // So that it is there at once, and nothing jumps.
  const below = places.filter((place) => place.parentElement?.className === "diagram-below");
  const later = below.map((place) => {
    const known = pictures.get(`${dark}${place.textContent}`);
    if (known) lastPictures.set(root, known);
    return async () => drawBelow(root, place, dark);
  });
  await loadMermaid(dark);
  for (const draw of later) draw().catch(console.error);
  for (const place of places.filter((place) => !below.includes(place))) {
    const figure = document.createElement("figure");
    figure.className = "diagram";
    drawings.set(figure, { source: place.textContent, dark });
    try {
      figure.innerHTML = await diagramOf(place.textContent, dark);
    } catch (error) {
      const line = lineOf(error);
      figure.className = "diagram problem";
      figure.title = error.message;
      figure.textContent = root.closest?.(".editor")
        ? "This diagram cannot be drawn yet. Click here to see why."
        : `This diagram cannot be drawn. There is a mistake${line ? ` near its line ${line}` : ""}.`;
    }
    place.replaceWith(figure);
  }
}

const turns = new WeakMap();

/** Says whether what was started for an element is still wanted. A newer call overtakes an older one. */
function takeTurn(element) {
  const turn = (turns.get(element) ?? 0) + 1;
  turns.set(element, turn);
  return () => turns.get(element) === turn;
}

/**
 * Draws the Mermaid in the `data-mermaid` of all elements below `root`, one at a time.
 * What is known is there at once, and nothing shows a picture of something else.
 */
export async function drawSmallDiagrams(root, dark) {
  const isLatest = takeTurn(root);
  const isWanted = () => isLatest() && root.isConnected;
  const waiting = [];
  for (const place of root.querySelectorAll("[data-mermaid]")) {
    const source = place.dataset.mermaid;
    const key = `${dark}${source}`;
    // The page uses its elements again for something else.
    if (shown.get(place) === key) continue;
    const known = pictures.get(key);
    place.innerHTML = known ?? "";
    if (known) {
      shown.set(place, key);
    } else {
      shown.delete(place);
      waiting.push([place, source, key]);
    }
  }
  if (waiting.length === 0) return;
  // Pictures of diagrams take their time, so they wait until the search is written.
  await new Promise((resolve) => setTimeout(resolve, SEARCH_PAUSE));
  if (!isWanted()) return;
  await loadMermaid(dark);
  for (const [place, source, key] of waiting) {
    if (!isWanted()) return;
    try {
      const picture = await diagramOf(source, dark);
      if (!isWanted()) return;
      place.innerHTML = picture;
      shown.set(place, key);
    } catch (error) {
      console.error(error);
    }
    await breathe();
  }
}

// What a block of a note was made of. Its look alone does not tell, because formulas out of view are light.
const origins = new WeakMap();

const isSame = (before, after) => origins.get(before) === origins.get(after)
  // The numbers of labelled formulas come from other blocks.
  && (!isLabelled(origins.get(after) ?? "") || before.isEqualNode(after));

// Replaces only the blocks that changed, so that nothing flickers or jumps while typing.
function update(container, content) {
  const before = [...container.childNodes];
  const after = [...content.childNodes];
  let start = 0;
  while (start < before.length && start < after.length && isSame(before[start], after[start])) start++;
  let end = 0;
  while (
    end < before.length - start && end < after.length - start
    && isSame(before[before.length - 1 - end], after[after.length - 1 - end])
  ) end++;
  const next = before[before.length - end] ?? null;
  for (const node of before.slice(start, before.length - end)) node.remove();
  for (const node of after.slice(start, after.length - end)) container.insertBefore(node, next);
}

/** Every block of code says its language and can be copied. */
function addCodeTools(root) {
  for (const code of root.querySelectorAll("pre.code")) {
    const block = document.createElement("div");
    block.className = "code-block";
    code.before(block);
    const language = document.createElement("span");
    language.className = "code-language";
    language.textContent = code.dataset.language ?? "";
    const button = document.createElement("button");
    button.type = "button";
    button.className = "copy-code";
    button.title = "Copy code";
    button.setAttribute("aria-label", "Copy code");
    block.append(code, language, button);
  }
}

/** Shows `html`, which the server has sanitised. A newer call overtakes an older one. */
export async function show(container, html, dark) {
  const isWanted = takeTurn(container);
  const draft = document.createElement("template");
  draft.innerHTML = html;
  // Drawing puts one block in place of another, so they keep their order. Diagrams look different in the dark.
  const hasDiagram = (block) => block.matches?.("pre.diagram") || block.querySelector?.("pre.diagram");
  const written = [...draft.content.childNodes].map((block) => {
    return `${hasDiagram(block) ? dark : ""}${block.outerHTML ?? block.data}`;
  });
  const scroller = scrollerOf(container);
  const results = await Promise.allSettled([drawFormulas(draft.content, scroller), drawDiagrams(draft.content, dark)]);
  for (const result of results) if (result.status === "rejected") console.error(result.reason);
  addCodeTools(draft.content);
  draft.content.childNodes.forEach((block, index) => origins.set(block, written[index]));
  if (!isWanted()) return;
  update(container, draft.content);
  if (!scroller) return;
  const places = [...container.querySelectorAll(".math-inline, .math-display")];
  near(places, scroller).forEach(complete);
  watch(places, scroller);
  drawFormulas(container).catch(console.error);
}
