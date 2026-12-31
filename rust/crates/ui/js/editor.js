// The page side of the note editor.
//
// Every child of the editor is a row: a line of the text, or something that stands for several.
// Positions are given as [row, letters], counted in UTF-16 units. An element with `data-length`
// counts as that many letters, whatever is inside.

const ELEMENT = Node.ELEMENT_NODE;
const TEXT = Node.TEXT_NODE;

const lengthOf = (node) => (node.nodeType === ELEMENT ? node.dataset.length : undefined);

/** The first row that can be seen and stays on the page. */
function firstSeen(editor, top, isKept) {
  let [low, high] = [0, editor.children.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    let seen = middle;
    // What is folded away has no place. The heading above it has.
    while (seen > low && editor.children[seen].classList.contains("away")) seen--;
    if (editor.children[seen].getBoundingClientRect().bottom <= top) low = middle + 1;
    else high = middle;
  }
  for (let index = low; index < editor.children.length; index++) {
    const row = editor.children[index];
    if (isKept(index) && !row.classList.contains("away")) return row;
  }
}

/**
 * Puts `rows`, as HTML, in place of `count` rows from `start` on. Something keeps its place on the screen: the
 * row with the cursor, which was `before` and now is `after`, or else the first row that does not change.
 */
export function replaceRows(editor, start, count, rows, before, after) {
  const page = editor.closest(".writing");
  const view = page.getBoundingClientRect();
  const topOf = (row) => row.getBoundingClientRect().top;
  const cursor = editor.children[before];
  const isSeen = cursor && topOf(cursor) < view.bottom && cursor.getBoundingClientRect().bottom > view.top;
  const kept = isSeen ? null : firstSeen(editor, view.top, (index) => index < start || index >= start + count);
  const isAbove = Boolean(kept) && start < editor.children.length
    && Boolean(kept.compareDocumentPosition(editor.children[start]) & Node.DOCUMENT_POSITION_FOLLOWING);
  const top = isSeen ? topOf(cursor) : kept && topOf(kept);
  const draft = document.createElement("template");
  draft.innerHTML = rows.join("");
  for (let left = count; left > 0; left--) editor.children[start]?.remove();
  editor.insertBefore(draft.content, editor.children[start] ?? null);
  // What is above all that has changed cannot have moved. Asking would cost time with every key.
  if (isSeen ? before <= start && after === before : isAbove) return;
  const now = isSeen ? editor.children[after] : kept;
  if (now && page.scrollTop > 0) page.scrollTop += topOf(now) - top;
}

/** Writes the number of its line next to every row. */
export function setNumbers(editor, numbers) {
  numbers.forEach((number, index) => {
    const row = editor.children[index];
    if (row && row.dataset.number !== String(number)) row.dataset.number = number;
  });
}

// A column of numbers is written in parts, because a new line only changes the last one.
const PART = 100;

/** Writes the numbers of all lines into a column beside them. */
export function setColumn(column, numbers) {
  const count = Math.ceil(numbers.length / PART);
  for (let index = 0; index < count; index++) {
    const part = column.children[index] ?? column.appendChild(document.createElement("div"));
    const text = numbers.subarray(index * PART, (index + 1) * PART).join("\n");
    if (part.textContent !== text) part.textContent = text;
  }
  while (column.children.length > count) column.lastElementChild.remove();
}

/** Marks the number of the line with the cursor, or none if `row` is negative. */
export function setCurrent(column, row, number) {
  column.style.setProperty("--row", row);
  if (row < 0) delete column.dataset.current;
  else column.dataset.current = number;
}

/** The letters of a row in front of a place in the page. */
function lettersBefore(row, node, offset) {
  let letters = 0;
  const visit = (at) => {
    const length = lengthOf(at);
    if (length !== undefined) {
      if (at.contains(node)) return true;
      letters += Number(length);
      return false;
    }
    if (at.nodeType === TEXT) {
      letters += at === node ? offset : at.length;
      return at === node;
    }
    for (let index = 0; index <= at.childNodes.length; index++) {
      if (at === node && index === offset) return true;
      if (index < at.childNodes.length && visit(at.childNodes[index])) return true;
    }
    return false;
  };
  visit(row);
  return letters;
}

const lettersOf = (row) => Number(lengthOf(row) ?? lettersBefore(row, row, row.childNodes.length));

function positionOf(editor, node, offset) {
  if (node === editor) {
    if (offset < editor.children.length) return [offset, 0];
    const last = editor.lastElementChild;
    return last && [editor.children.length - 1, lettersOf(last)];
  }
  let row = node;
  while (row && row.parentNode !== editor) row = row.parentNode;
  if (!row) return null;
  return [Array.prototype.indexOf.call(editor.children, row), lettersBefore(row, node, offset)];
}

/** The place in the page that belongs to a position. */
export function placeOf(editor, [index, letters]) {
  const row = editor.children[index];
  if (!row) return [editor, editor.childNodes.length];
  if (lengthOf(row) !== undefined) return [editor, index];
  let left = letters;
  let place = null;
  const visit = (at) => {
    const length = lengthOf(at);
    if (length !== undefined) {
      // A box or a formula stands for several letters. All of them are in front of it.
      if (left < Number(length)) place = [at.parentNode, [...at.parentNode.childNodes].indexOf(at)];
      left -= Number(length);
      return;
    }
    if (at.nodeType === TEXT) {
      // Hidden letters have no place on the page. The seen ones after them do.
      const isSeen = !at.parentElement.classList.contains("hidden-sign");
      if (isSeen && left <= at.length) place = [at, Math.max(left, 0)];
      left -= at.length;
      return;
    }
    for (const child of at.childNodes) if (!place) visit(child);
  };
  visit(row);
  if (place) return place;
  // An empty line, or one of which nothing is seen.
  const line = [...row.childNodes];
  const end = line.findIndex((child) => child.nodeName === "BR");
  return [row, end < 0 ? line.length : end];
}

/** [row, letters] of where a selection began and of where it ended, or nothing if it is elsewhere. */
export function readSelection(editor) {
  const selection = document.getSelection();
  if (!selection.anchorNode || !editor.contains(selection.anchorNode)) return [];
  const anchor = positionOf(editor, selection.anchorNode, selection.anchorOffset);
  const focus = selection.focusNode && editor.contains(selection.focusNode)
    ? positionOf(editor, selection.focusNode, selection.focusOffset)
    : anchor;
  return anchor && focus ? [...anchor, ...focus] : [];
}

export function writeSelection(editor, anchorAt, focusAt) {
  const [anchor, focus] = [placeOf(editor, anchorAt), placeOf(editor, focusAt)];
  const selection = document.getSelection();
  const isThere = selection.anchorNode === anchor[0] && selection.anchorOffset === anchor[1]
    && selection.focusNode === focus[0] && selection.focusOffset === focus[1];
  if (!isThere) selection.setBaseAndExtent(...anchor, ...focus);
}

/** Where a click at window coordinates would put the cursor. */
export function positionAt(editor, x, y) {
  const found = document.caretPositionFromPoint?.(x, y);
  const range = found ? null : document.caretRangeFromPoint?.(x, y);
  const [node, offset] = found ? [found.offsetNode, found.offset] : [range?.startContainer, range?.startOffset];
  return (node && editor.contains(node) && positionOf(editor, node, offset)) || [];
}

/** What `event` is about to replace: [row, letters] of its start and its end. */
export function replacedRange(editor, event) {
  const [range] = event.getTargetRanges();
  if (!range) return [];
  const start = positionOf(editor, range.startContainer, range.startOffset);
  const end = positionOf(editor, range.endContainer, range.endOffset);
  return start && end ? [...start, ...end] : [];
}

const segments = (granularity) => new Intl.Segmenter(undefined, { granularity });
const words = segments("word");
const letters = segments("grapheme");
// No letter is longer than this, however many signs it is made of.
const MAX_LETTER = 64;

/** The units of the letter or the word at the end of a line, or at its start. */
export function lengthOfStep(line, isWord, isForward) {
  const part = isWord ? line : isForward ? line.slice(0, MAX_LETTER) : line.slice(-MAX_LETTER);
  const found = [...(isWord ? words : letters).segment(part)];
  if (!isForward) found.reverse();
  // Spaces and signs go together with the word behind them.
  const end = isWord ? found.findIndex((segment) => segment.isWordLike) : 0;
  return found.slice(0, end < 0 ? found.length : end + 1).reduce((sum, { segment }) => sum + segment.length, 0);
}

/** The window coordinates of a position: [left, top, bottom]. */
export function caretBounds(editor, position) {
  const [node, offset] = placeOf(editor, position);
  const range = document.createRange();
  range.setStart(node, offset);
  range.collapse(true);
  const caret = range.getBoundingClientRect();
  if (caret.height > 0) return [caret.left, caret.top, caret.bottom];
  // Empty lines have no letters to measure.
  const line = editor.children[position[0]];
  if (!line) return [0, 0, 0];
  const end = line.querySelector(":scope > br")?.getBoundingClientRect();
  if (end?.height > 0) return [end.left, end.top, end.bottom];
  const bounds = line.getBoundingClientRect();
  return [bounds.left + parseFloat(getComputedStyle(line).paddingLeft), bounds.top, bounds.bottom];
}

/** Whether the cursor is on the first or the last visual line of its row. */
export function isAtEdge(editor, position, isDown) {
  const line = editor.children[position[0]];
  if (!line) return true;
  const [, top, bottom] = caretBounds(editor, position);
  const bounds = line.getBoundingClientRect();
  const height = bottom - top;
  return isDown ? bounds.bottom - bottom < height * 0.8 : top - bounds.top < height * 0.8;
}

/** Scrolls just as far as needed to see the cursor. The islands above and below cover some of the page. */
export function revealCaret(editor, position) {
  const page = editor.closest(".writing");
  if (!page) return;
  const [left, top, bottom] = caretBounds(editor, position);
  const bounds = page.getBoundingClientRect();
  // So does the bar that says what is wrong with a formula.
  const bar = page.parentElement.querySelector(":scope > .problem-bar");
  const covered = bar ? bounds.bottom - bar.getBoundingClientRect().top + 8 : 0;
  const [above, below] = [top - bounds.top - 56, bottom - bounds.bottom + Math.max(56, covered)];
  if (above < 0) page.scrollTop += above;
  else if (below > 0) page.scrollTop += below;
  if (page.scrollWidth <= page.clientWidth) return;
  // Lines of code go on to the right, and disappear below their numbers.
  const line = editor.children[position[0]];
  const numbers = line ? parseFloat(getComputedStyle(line, "::before").width) || 0 : 0;
  const [before, after] = [left - bounds.left - numbers - 24, left - bounds.left - page.clientWidth + 40];
  if (before < 0) page.scrollLeft += before;
  else if (after > 0) page.scrollLeft += after;
}

/** Shows the tools of the block of code under the pointer. */
export function showCodeTools(editor, target) {
  let row = target;
  while (row && row.parentNode !== editor) row = row.parentNode;
  while (row?.classList.contains("code-line") && !row.classList.contains("filled-top")) row = row.previousElementSibling;
  const wanted = row?.classList.contains("fence") ? row : null;
  for (const shown of editor.querySelectorAll(".fence.pointed")) if (shown !== wanted) shown.classList.remove("pointed");
  wanted?.classList.add("pointed");
}
