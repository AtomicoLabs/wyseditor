const BLOCKS = "p, h1, h2, h3, h4, h5, h6";
const ATOMS = "figure[data-wys-id], hr[data-wys-id], [data-wys-atom][data-wys-id]";

export function graphemes(text) {
  return [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text || "")].map((part) => part.segment);
}

export function graphemeCount(text) {
  return graphemes(text).length;
}

export function utf16Offset(text, graphemeOffset) {
  return graphemes(text).slice(0, graphemeOffset).join("").length;
}

export function graphemeOffset(text, utf16) {
  return graphemeCount((text || "").slice(0, utf16));
}

export function topLevelBlocks(doc) {
  const out = [];
  const walk = (nodes) => {
    for (const node of nodes || []) {
      if (node.type === "paragraph" || node.type === "heading") out.push(node);
      else if (node.content) walk(node.content);
    }
  };
  walk(doc.content);
  return out;
}

export function isAtomNode(node) {
  return node && !["paragraph", "heading", "quote", "aside", "bulletList", "orderedList", "taskList", "listItem", "taskItem", "text", "hardBreak"].includes(node.type);
}

export function atomSelector() {
  return ATOMS;
}

export function blockLength(block) {
  return graphemeCount((block.content || []).map((node) => node.text || "").join(""));
}

export function pointInBlock(block, offset) {
  let remaining = Math.max(0, offset);
  for (const child of block.content || []) {
    if (child.type !== "text") continue;
    const len = graphemeCount(child.text || "");
    if (remaining <= len) return { id: child.id, offset: remaining };
    remaining -= len;
  }
  if (!(block.content || []).length) return { id: block.id, offset: 0 };
  const last = [...block.content].reverse().find((child) => child.type === "text");
  return last ? { id: last.id, offset: graphemeCount(last.text || "") } : { id: block.id, offset: 0 };
}

export function readDomSelection(editor) {
  const selection = window.getSelection();
  if (!selection || selection.rangeCount === 0) return null;
  if (!editor.contains(selection.anchorNode) || !editor.contains(selection.focusNode)) return null;
  return {
    anchor: domPointToCore(editor, selection.anchorNode, selection.anchorOffset),
    head: domPointToCore(editor, selection.focusNode, selection.focusOffset),
  };
}

export function writeDomSelection(editor, doc, selection) {
  const anchor = corePointToDom(editor, doc, selection.anchor);
  const head = corePointToDom(editor, doc, selection.head);
  if (!anchor || !head) return;
  const range = document.createRange();
  range.setStart(anchor.node, anchor.offset);
  range.collapse(true);
  const sel = window.getSelection();
  sel.removeAllRanges();
  sel.addRange(range);
  if (anchor.node !== head.node || anchor.offset !== head.offset) {
    sel.extend(head.node, head.offset);
  }
}

function corePointToDom(editor, doc, point) {
  const byId = editor.querySelector(`[data-wys-id="${cssEscape(point.id)}"]`);
  if (byId?.matches("span")) {
    const textNode = firstText(byId) || byId;
    const text = textNode.textContent || "";
    return { node: textNode.nodeType === Node.TEXT_NODE ? textNode : byId, offset: utf16Offset(text, point.offset) };
  }
  if (byId?.matches(BLOCKS)) {
    return pointInElement(byId, point.offset);
  }
  if (byId?.matches(ATOMS) || byId?.matches("figure, hr, [data-wys-atom]")) {
    return pointAroundAtom(byId, point.offset);
  }
  const block = topLevelBlocks(doc).find((item) => item.id === point.id);
  if (block) {
    const el = editor.querySelector(`[data-wys-id="${cssEscape(block.id)}"]`);
    if (el) return pointInElement(el, point.offset);
  }
  const fallback = editor.querySelector(BLOCKS);
  return fallback ? pointInElement(fallback, 0) : null;
}

function pointAroundAtom(element, offset) {
  const parent = element.parentNode;
  const index = [...parent.childNodes].indexOf(element);
  if (offset <= 0) return { node: parent, offset: Math.max(0, index) };
  return { node: parent, offset: index + 1 };
}

function pointInElement(element, graphemeOff) {
  const text = element.textContent || "";
  const target = utf16Offset(text, graphemeOff);
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let seen = 0;
  let node = walker.nextNode();
  if (!node) return { node: element, offset: 0 };
  while (node) {
    const len = node.textContent.length;
    if (seen + len >= target) return { node, offset: target - seen };
    seen += len;
    node = walker.nextNode();
  }
  const last = lastText(element);
  return last ? { node: last, offset: last.textContent.length } : { node: element, offset: 0 };
}

function domPointToCore(editor, node, offset) {
  const element = node.nodeType === Node.TEXT_NODE ? node.parentElement : node;
  const span = element?.closest?.("span[data-wys-id]");
  if (span && editor.contains(span)) {
    const text = span.textContent || "";
    const utf16 = node.nodeType === Node.TEXT_NODE ? offset : text.length;
    return { id: span.dataset.wysId, offset: graphemeOffset(text, utf16) };
  }
  const atom = element?.closest?.(ATOMS) || (element?.matches?.(ATOMS) ? element : null);
  if (atom && editor.contains(atom)) {
    return { id: atom.dataset.wysId, offset: offset > 0 ? 1 : 0 };
  }
  if (node === editor || element === editor) {
    const after = editor.childNodes[offset];
    const before = editor.childNodes[offset - 1];
    if (isAtomElement(after)) return { id: after.dataset.wysId, offset: 0 };
    if (isAtomElement(before)) return { id: before.dataset.wysId, offset: 1 };
    if (after?.dataset?.wysId && after.matches?.(BLOCKS)) return { id: after.dataset.wysId, offset: 0 };
    if (before?.dataset?.wysId && before.matches?.(BLOCKS)) {
      return { id: before.dataset.wysId, offset: graphemeCount(before.textContent || "") };
    }
  }
  const block = element?.closest?.(BLOCKS);
  if (block && editor.contains(block)) {
    const pre = document.createRange();
    pre.selectNodeContents(block);
    try {
      pre.setEnd(node, offset);
    } catch {
      return { id: block.dataset.wysId, offset: 0 };
    }
    return { id: block.dataset.wysId, offset: graphemeCount(pre.toString()) };
  }
  const first = editor.querySelector(BLOCKS);
  return { id: first?.dataset.wysId || "p1", offset: 0 };
}

function isAtomElement(node) {
  return Boolean(node?.matches?.(ATOMS) || node?.matches?.("figure, hr, [data-wys-atom]"));
}

function firstText(element) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  return walker.nextNode();
}

function lastText(element) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let last = null;
  let node = walker.nextNode();
  while (node) {
    last = node;
    node = walker.nextNode();
  }
  return last;
}

function cssEscape(value) {
  if (window.CSS?.escape) return CSS.escape(value);
  return String(value).replaceAll('"', '\\"');
}
