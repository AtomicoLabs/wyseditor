import { renderDocument } from "./render.js";
import {
  atomSelector,
  blockLength,
  isAtomNode,
  pointInBlock,
  readDomSelection,
  topLevelBlocks,
  writeDomSelection,
} from "./selection.js";

export class EditorController {
  constructor(session) {
    this.session = session;
    this.theme = "standard";
    this.state = JSON.parse(session.state());
  }

  apply(command) {
    this.state = JSON.parse(this.session.apply(JSON.stringify(command)));
    return this.state;
  }

  insertText(text) { return this.apply({ op: "insertText", text }); }
  split() { return this.apply({ op: "split" }); }
  deleteBackward() { return this.apply({ op: "deleteBackward" }); }
  deleteForward() { return this.apply({ op: "deleteForward" }); }
  deleteSelection() { return this.apply({ op: "deleteSelection" }); }
  setSelection(selection) { return this.apply({ op: "setSelection", selection }); }
  toggleMark(mark) { return this.apply({ op: "toggleMark", mark }); }
  setBlock(block, level) {
    const command = { op: "setBlock", block };
    if (level) command.level = level;
    return this.apply(command);
  }
  undo() { return this.apply({ op: "undo" }); }
  redo() { return this.apply({ op: "redo" }); }
  paste(text) { return this.apply({ op: "paste", text }); }
  toggleTask() { return this.apply({ op: "toggleTask" }); }
  insertImage(src, alt = "", caption = "") {
    return this.apply({ op: "insertImage", src, alt, caption });
  }

  html() { return this.session.export_doc("html"); }
  markdown() { return this.session.export_doc("markdown"); }
  exportDoc(kind) { return this.session.export_doc(kind); }

  accessibilityLabel() {
    return (this.state.doc.content || []).map((node) => {
      if (node.type === "heading") return `Heading ${node.level || 1}, ${plain(node)}`;
      if (node.type === "quote") return `Quote, ${plain(node)}`;
      if (node.type === "aside") return `Aside, ${plain(node)}`;
      if (["bulletList", "orderedList", "taskList"].includes(node.type)) return `List, ${plain(node)}`;
      return plain(node);
    }).join(". ");
  }
}

export class EditorView {
  constructor(element, controller) {
    this.element = element;
    this.controller = controller;
    this.composing = false;
    this.reloading = false;
    this.skipBeforeInput = false;
    this.telemetry = null;
    this.onAfterReload = null;
    this.allowsEditing = true;
    this.markedBlockIDs = [];
    this.revealBlockID = null;
    this.noteSpans = [];
    this.element.setAttribute("aria-label", controller.accessibilityLabel());
    this.reload();
    this.element.addEventListener("compositionstart", () => { this.composing = true; });
    this.element.addEventListener("compositionend", (event) => {
      this.composing = false;
      this.syncFromDom();
      if (event.data) this.controller.insertText(event.data);
      this.reload();
    });
    this.element.addEventListener("keydown", (event) => this.onKeyDown(event));
    this.element.addEventListener("beforeinput", (event) => this.onBeforeInput(event));
    this.element.addEventListener("mouseup", () => this.syncFromDom());
    this.element.addEventListener("keyup", () => this.syncFromDom());
    this.element.addEventListener("mousedown", (event) => {
      if (event.target.closest("input[data-wys-task]")) event.preventDefault();
      const atom = event.target.closest(atomSelector());
      if (!atom || !this.element.contains(atom)) return;
      event.preventDefault();
      this.selectAtom(atom.dataset.wysId);
    });
    this.element.addEventListener("click", (event) => {
      const box = event.target.closest("input[data-wys-task]");
      if (!box) return;
      event.preventDefault();
      this.toggleTaskFromCheckbox(box);
    });
    this.element.addEventListener("focus", () => {
      if (this.reloading || this.composing) return;
      if (readDomSelection(this.element)) this.syncFromDom();
      else writeDomSelection(this.element, this.controller.state.doc, this.controller.state.selection);
    });
    document.addEventListener("selectionchange", () => {
      if (this.reloading || this.composing) return;
      if (document.activeElement !== this.element && !this.element.contains(document.activeElement)) return;
      this.syncFromDom();
    });
    this.element.addEventListener("paste", (event) => {
      event.preventDefault();
      this.syncFromDom();
      const text = event.clipboardData?.getData("text/plain") || this.clipboard || "";
      this.controller.paste(text);
      this.reload();
    });
    this.element.addEventListener("cut", (event) => {
      event.preventDefault();
      this.cut();
    });
    this.element.addEventListener("copy", (event) => {
      const text = window.getSelection()?.toString() || "";
      event.clipboardData?.setData("text/plain", text);
      event.preventDefault();
    });
  }

  reload() {
    this.reloading = true;
    this.element.innerHTML = renderDocument(this.controller.state.doc);
    this.element.setAttribute("aria-label", this.controller.accessibilityLabel());
    writeDomSelection(this.element, this.controller.state.doc, this.controller.state.selection);
    this.paintReview();
    this.reloading = false;
    this.telemetry?.markHandled();
    this.onAfterReload?.();
  }

  paintReview() {
    this.element.contentEditable = this.allowsEditing ? "true" : "true";
    this.element.dataset.readonly = this.allowsEditing ? "false" : "true";
    for (const id of this.markedBlockIDs) {
      const node = this.element.querySelector(`[data-wys-id="${CSS.escape(id)}"]`);
      if (node) node.classList.add("wys-marked");
    }
    for (const span of this.noteSpans) {
      paintNote(this.element, span);
    }
    this.paintAtomSelection();
  }

  paintAtomSelection() {
    const { anchor, head } = this.controller.state.selection;
    for (const node of this.element.querySelectorAll(atomSelector())) {
      const selected = anchor.id === node.dataset.wysId || head.id === node.dataset.wysId;
      node.classList.toggle("wys-atom-selected", selected);
    }
  }

  selectAtom(id) {
    if (!id) return;
    this.controller.setSelection({
      anchor: { id, offset: 0 },
      head: { id, offset: 1 },
    });
    this.element.focus();
    this.reload();
  }

  hasMarginMark(id) {
    return Boolean(this.element.querySelector(`[data-wys-id="${CSS.escape(id)}"].wys-marked`));
  }

  revealMarkedBlock() {
    if (!this.revealBlockID) return;
    this.element.querySelector(`[data-wys-id="${CSS.escape(this.revealBlockID)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  blockFrames() {
    const frames = {};
    for (const node of this.element.querySelectorAll("[data-wys-id]")) {
      const id = node.dataset.wysId;
      if (!id || frames[id]) continue;
      const rect = node.getBoundingClientRect();
      frames[id] = { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
    }
    return frames;
  }

  noteSelection() {
    return noteSelectionFromState(this.controller.state);
  }

  hasNotePaint(id) {
    return Boolean(this.element.querySelector(`[data-wys-note="${CSS.escape(id)}"]`));
  }

  syncFromDom() {
    if (this.reloading || this.composing) return;
    const selection = readDomSelection(this.element);
    if (!selection) return;
    if (sameSelection(this.controller.state.selection, selection)) return;
    this.controller.setSelection(selection);
  }

  toggleTaskFromCheckbox(box) {
    const item = box.closest("li[data-wys-task]");
    const blockEl = item?.querySelector("p, h1, h2, h3, h4, h5, h6");
    if (!blockEl) return;
    const blocks = topLevelBlocks(this.controller.state.doc);
    const index = blocks.findIndex((block) => block.id === blockEl.dataset.wysId);
    if (index < 0) return;
    const current = this.controller.state.selection.head;
    const inBlock = current.id === blocks[index].id
      || (blocks[index].content || []).some((child) => child.id === current.id);
    if (!inBlock) this.placeCaret(index, 0);
    this.controller.toggleTask();
    this.reload();
  }

  moveAcrossAtom(direction) {
    this.syncFromDom();
    const doc = this.controller.state.doc;
    const selection = this.controller.state.selection;
    const nodes = doc.content || [];
    const head = selection.head;
    const atomIndex = nodes.findIndex((node) => node.id === head.id && isAtomNode(node));
    if (atomIndex >= 0) {
      if (selection.anchor.id === head.id && selection.anchor.offset !== head.offset) {
        const target = direction > 0 ? nodes[atomIndex + 1] : nodes[atomIndex - 1];
        if (!target) return true;
        this.placeOnNode(target, direction > 0 ? 0 : nodeLength(target));
        return true;
      }
      if (direction > 0 && head.offset === 0) {
        this.controller.setSelection({ anchor: { id: head.id, offset: 1 }, head: { id: head.id, offset: 1 } });
        this.reload();
        return true;
      }
      if (direction < 0 && head.offset === 1) {
        this.controller.setSelection({ anchor: { id: head.id, offset: 0 }, head: { id: head.id, offset: 0 } });
        this.reload();
        return true;
      }
      const target = direction > 0 ? nodes[atomIndex + 1] : nodes[atomIndex - 1];
      if (!target) return true;
      this.placeOnNode(target, direction > 0 ? 0 : nodeLength(target));
      return true;
    }
    const blockIndex = nodes.findIndex((node) => node.id === head.id || containsID(node, head.id));
    if (blockIndex < 0) return false;
    const block = nodes[blockIndex];
    if (direction > 0 && isAtomNode(nodes[blockIndex + 1]) && caretAtEnd(block, head)) {
      this.controller.setSelection({
        anchor: { id: nodes[blockIndex + 1].id, offset: 0 },
        head: { id: nodes[blockIndex + 1].id, offset: 0 },
      });
      this.reload();
      return true;
    }
    if (direction < 0 && isAtomNode(nodes[blockIndex - 1]) && caretAtStart(block, head)) {
      this.controller.setSelection({
        anchor: { id: nodes[blockIndex - 1].id, offset: 1 },
        head: { id: nodes[blockIndex - 1].id, offset: 1 },
      });
      this.reload();
      return true;
    }
    return false;
  }

  placeOnNode(node, offset) {
    if (isAtomNode(node)) {
      this.controller.setSelection({
        anchor: { id: node.id, offset: offset > 0 ? 1 : 0 },
        head: { id: node.id, offset: offset > 0 ? 1 : 0 },
      });
    } else {
      const point = pointInBlock(node, offset);
      this.controller.setSelection({ anchor: point, head: point });
    }
    this.element.focus();
    this.reload();
  }

  placeCaret(blockIndex, offset) {
    const block = topLevelBlocks(this.controller.state.doc)[blockIndex];
    if (!block) return;
    const point = pointInBlock(block, offset);
    this.controller.setSelection({ anchor: point, head: point });
    this.element.focus();
    writeDomSelection(this.element, this.controller.state.doc, this.controller.state.selection);
  }

  selectRange(blockIndex, from, to) {
    const block = topLevelBlocks(this.controller.state.doc)[blockIndex];
    if (!block) return;
    const end = to == null ? blockLength(block) : to;
    const selection = {
      anchor: pointInBlock(block, from),
      head: pointInBlock(block, end),
    };
    this.controller.setSelection(selection);
    this.element.focus();
    writeDomSelection(this.element, this.controller.state.doc, this.controller.state.selection);
  }

  typeText(text) {
    if (!this.allowsEditing) return;
    if (text === "\n") this.controller.split();
    else this.controller.insertText(text);
    this.reload();
  }

  cut() {
    this.syncFromDom();
    let text = window.getSelection()?.toString() || "";
    if (text && coversWholeBlocks(this.controller.state)) text += "\n";
    this.clipboard = text;
    navigator.clipboard?.writeText(text).catch(() => {});
    if (!samePoint(this.controller.state.selection)) {
      this.controller.deleteSelection();
    }
    this.reload();
  }

  onKeyDown(event) {
    if (this.composing) return;
    if (!this.allowsEditing && isEditKey(event) && event.key.toLowerCase() !== "c") {
      if (!(event.metaKey || event.ctrlKey) || ["z", "x", "v"].includes(event.key.toLowerCase())) {
        event.preventDefault();
        return;
      }
    }
    if (isEditKey(event)) this.telemetry?.markInput();
    const meta = event.metaKey || event.ctrlKey;
    if (meta && event.key.toLowerCase() === "z") {
      event.preventDefault();
      this.syncFromDom();
      if (event.shiftKey) this.controller.redo();
      else this.controller.undo();
      this.reload();
      return;
    }
    if (meta && event.key.toLowerCase() === "x") {
      event.preventDefault();
      this.cut();
      return;
    }
    if (meta && event.key.toLowerCase() === "v") {
      event.preventDefault();
      this.syncFromDom();
      const applyPaste = (text) => {
        this.controller.paste(text || this.clipboard || "");
        this.reload();
      };
      if (navigator.clipboard?.readText) {
        navigator.clipboard.readText().then(applyPaste).catch(() => applyPaste(this.clipboard || ""));
      } else {
        applyPaste(this.clipboard || "");
      }
      return;
    }
    if ((event.key === "ArrowLeft" || event.key === "ArrowRight") && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) {
      if (this.moveAcrossAtom(event.key === "ArrowRight" ? 1 : -1)) {
        event.preventDefault();
        return;
      }
    }
    if (event.key === "Enter") {
      event.preventDefault();
      this.armSkipBeforeInput();
      this.syncFromDom();
      this.controller.split();
      this.reload();
    } else if (event.key === "Backspace") {
      event.preventDefault();
      this.armSkipBeforeInput();
      this.syncFromDom();
      this.controller.deleteBackward();
      this.reload();
    } else if (event.key === "Delete") {
      event.preventDefault();
      this.syncFromDom();
      this.controller.deleteForward();
      this.reload();
    }
  }

  armSkipBeforeInput() {
    this.skipBeforeInput = true;
    queueMicrotask(() => {
      this.skipBeforeInput = false;
    });
  }

  onBeforeInput(event) {
    if (this.composing) return;
    if (!this.allowsEditing) {
      event.preventDefault();
      return;
    }
    if (this.skipBeforeInput) {
      event.preventDefault();
      this.skipBeforeInput = false;
      return;
    }
    const type = event.inputType;
    if (type === "insertText" && event.data) {
      event.preventDefault();
      this.telemetry?.markInput();
      this.syncFromDom();
      this.controller.insertText(event.data);
      this.reload();
    } else if (type === "insertParagraph" || type === "insertLineBreak") {
      event.preventDefault();
      this.syncFromDom();
      this.controller.split();
      this.reload();
    } else if (type === "deleteContentBackward") {
      event.preventDefault();
      this.syncFromDom();
      this.controller.deleteBackward();
      this.reload();
    } else if (type === "deleteContentForward") {
      event.preventDefault();
      this.syncFromDom();
      this.controller.deleteForward();
      this.reload();
    } else if (type === "insertFromPaste") {
      event.preventDefault();
    }
  }
}

function isEditKey(event) {
  if (event.metaKey || event.ctrlKey) {
    const key = event.key.toLowerCase();
    return key === "z" || key === "x" || key === "v";
  }
  return event.key === "Enter" || event.key === "Backspace" || event.key === "Delete" || event.key.length === 1;
}

function samePoint(selection) {
  return selection.anchor.id === selection.head.id && selection.anchor.offset === selection.head.offset;
}

function sameSelection(left, right) {
  return left.anchor.id === right.anchor.id
    && left.anchor.offset === right.anchor.offset
    && left.head.id === right.head.id
    && left.head.offset === right.head.offset;
}

function coversWholeBlocks(state) {
  const blocks = topLevelBlocks(state.doc);
  const locate = (point) => {
    for (let i = 0; i < blocks.length; i += 1) {
      const block = blocks[i];
      if (block.id === point.id) return { block: i, offset: point.offset };
      let offset = 0;
      for (const child of block.content || []) {
        if (child.id === point.id) return { block: i, offset: offset + point.offset };
        offset += (child.text || "").length;
      }
    }
    return null;
  };
  const start = locate(state.selection.anchor);
  const end = locate(state.selection.head);
  if (!start || !end) return false;
  const from = start.block < end.block || (start.block === end.block && start.offset <= end.offset) ? start : end;
  const to = from === start ? end : start;
  return from.offset === 0 && to.offset === blockLength(blocks[to.block]);
}

function noteSelectionFromState(state) {
  const start = locatePoint(state.doc, state.selection.anchor);
  const end = locatePoint(state.doc, state.selection.head);
  if (!start || !end || start.blockID !== end.blockID) return null;
  const lower = Math.min(start.offset, end.offset);
  const upper = Math.max(start.offset, end.offset);
  if (lower === upper) return null;
  const text = start.text;
  const quote = text.slice(lower, upper);
  if (!quote.trim()) return null;
  return {
    blockID: start.blockID,
    quote,
    prefix: text.slice(Math.max(0, lower - 24), lower),
    suffix: text.slice(upper, Math.min(text.length, upper + 24)),
  };
}

function locatePoint(doc, point) {
  for (const node of doc.content || []) {
    if (["bulletList", "orderedList", "taskList"].includes(node.type)) {
      for (const item of node.content || []) {
        if (item.id === point.id || containsID(item, point.id)) {
          return { blockID: item.id, offset: localOffset(item, point), text: plain(item) };
        }
      }
    } else if (node.id === point.id || containsID(node, point.id)) {
      return { blockID: node.id, offset: localOffset(node, point), text: plain(node) };
    }
  }
  return null;
}

function containsID(node, id) {
  if (node.id === id) return true;
  return (node.content || []).some((child) => containsID(child, id));
}

function localOffset(node, point) {
  if (node.id === point.id) return point.offset;
  let cursor = 0;
  const walk = (current) => {
    if (current.text != null) {
      if (current.id === point.id) return cursor + point.offset;
      cursor += current.text.length;
      return null;
    }
    if ((current.type === "paragraph" || current.type === "heading") && current.id === point.id) {
      return cursor + point.offset;
    }
    for (const child of current.content || []) {
      const found = walk(child);
      if (found != null) return found;
    }
    return null;
  };
  return walk(node) ?? point.offset;
}

function paintNote(root, span) {
  const block = root.querySelector(`[data-wys-id="${CSS.escape(span.blockID)}"]`);
  if (!block) return;
  const [from, to] = span.range;
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  let cursor = 0;
  let node = walker.nextNode();
  while (node) {
    const next = cursor + node.textContent.length;
    if (to > cursor && from < next) {
      const start = Math.max(0, from - cursor);
      const end = Math.min(node.textContent.length, to - cursor);
      const range = document.createRange();
      range.setStart(node, start);
      range.setEnd(node, end);
      const mark = document.createElement("mark");
      mark.dataset.wysNote = span.id;
      mark.className = "wys-note";
      range.surroundContents(mark);
      return;
    }
    cursor = next;
    node = walker.nextNode();
  }
}

function plain(node) {
  if (node.text) return node.text;
  return (node.content || []).map(plain).join("");
}

function nodeLength(node) {
  if (!node) return 0;
  if (isAtomNode(node)) return 1;
  return blockLength(node);
}

function caretAtStart(block, point) {
  if (!block) return false;
  if (point.id === block.id) return point.offset === 0;
  const first = (block.content || []).find((child) => child.type === "text");
  if (!first) return true;
  return point.id === first.id && point.offset === 0;
}

function caretAtEnd(block, point) {
  if (!block) return false;
  if (point.id === block.id) return point.offset >= blockLength(block);
  const last = [...(block.content || [])].reverse().find((child) => child.type === "text");
  if (!last) return true;
  return point.id === last.id && point.offset >= blockLength(block);
}

export function jsonEquals(left, right) {
  if (left === right) return true;
  if (typeof left !== typeof right) return false;
  if (left && right && typeof left === "object") {
    if (Array.isArray(left) !== Array.isArray(right)) return false;
    if (Array.isArray(left)) {
      return left.length === right.length && left.every((value, i) => jsonEquals(value, right[i]));
    }
    const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
    return [...keys].every((key) => jsonEquals(left[key], right[key]));
  }
  return false;
}
