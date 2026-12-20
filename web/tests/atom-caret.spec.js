import { test, expect } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const fixture = JSON.parse(
  fs.readFileSync(
    path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../fixtures/sessions/atoms.json"),
    "utf8",
  ),
);

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await page.waitForFunction(() => window.wys && window.wys.controller);
  await page.evaluate(installAtomHelpers);
});

for (const atom of fixture.atoms) {
  test(`${atom.kind} caret contract`, async ({ page }) => {
    for (const atomCase of fixture.cases) {
      await loadDoc(page, atom.doc);
      await placeSlot(page, fixture.slots[atomCase.from]);
      for (const step of atomCase.steps) {
        await applyStep(page, step);
      }
      const view = await page.evaluate((expectedCaret) => window.__atomSnapshot(expectedCaret), atomCase.expect.caret || null);
      const expected = expectedState(atomCase);
      expect(view.blocks, `${atom.kind} ${atomCase.id} blocks`).toEqual(expected.blocks);
      if (expected.prevText != null) {
        expect(view.prevText, `${atom.kind} ${atomCase.id} prev`).toBe(expected.prevText);
      }
      if (expected.nextText != null) {
        expect(view.nextText, `${atom.kind} ${atomCase.id} next`).toBe(expected.nextText);
      }
      if (expected.texts) {
        expect(view.texts, `${atom.kind} ${atomCase.id} texts`).toEqual(expected.texts);
      }
      if (expected.selection) {
        expect(view.selection, `${atom.kind} ${atomCase.id} core selection`).toEqual(expected.selection);
        expect(view.domSelection, `${atom.kind} ${atomCase.id} dom selection`).toEqual(expected.selection);
      } else {
        expect(view.caret, `${atom.kind} ${atomCase.id} core caret`).toEqual(expected.caret);
        expect(view.domCaret, `${atom.kind} ${atomCase.id} dom caret`).toEqual(expected.caret);
      }
    }
  });
}

async function loadDoc(page, doc) {
  await page.evaluate((doc) => {
    const session = new window.wys.controller.session.constructor(JSON.stringify(doc));
    window.wys.session = session;
    window.wys.controller.session = session;
    window.wys.controller.state = JSON.parse(session.state());
    window.wys.view.reload();
  }, doc);
}

async function placeSlot(page, point) {
  await page.evaluate((point) => {
    window.wys.controller.setSelection({ anchor: point, head: point });
    window.wys.view.reload();
    window.wys.view.element.focus();
  }, point);
}

async function applyStep(page, step) {
  if (["type", "enter", "backspace", "delete", "arrow"].includes(step.do)) {
    await page.locator("#editor").focus();
  }
  if (step.do === "type") await page.keyboard.type(step.text);
  else if (step.do === "enter") await page.keyboard.press("Enter");
  else if (step.do === "backspace") await page.keyboard.press("Backspace");
  else if (step.do === "delete") await page.keyboard.press("Delete");
  else if (step.do === "arrow") {
    await page.keyboard.press(step.dir === "left" ? "ArrowLeft" : "ArrowRight");
  } else if (step.do === "clickAtom") {
    await page.locator("#editor [data-wys-id='atom']").click();
  }
}

function expectedState(atomCase) {
  const expectDoc = atomCase.expect;
  return {
    blocks: expectDoc.blocks,
    prevText: expectDoc.prevText,
    nextText: expectDoc.nextText,
    texts: expectDoc.texts,
    caret: resolveCaret(expectDoc.caret),
    selection: expectDoc.selection
      ? {
          anchor: fixture.slots[expectDoc.selection.anchor],
          head: fixture.slots[expectDoc.selection.head],
        }
      : null,
  };
}

function resolveCaret(caret) {
  if (!caret) return null;
  if (typeof caret === "string") return fixture.slots[caret];
  return caret;
}

function installAtomHelpers() {
  const isAtom = (node) => ["image", "horizontalRule", "opaque"].includes(node.type) || !["paragraph", "heading", "quote", "aside", "bulletList", "orderedList", "taskList", "listItem", "taskItem", "text", "hardBreak", "doc"].includes(node.type);

  const summarize = (doc) => {
    const blocks = (doc.content || []).map((node) => (node.type === "paragraph" ? "paragraph" : "atom"));
    const texts = (doc.content || []).filter((node) => node.type === "paragraph" || node.type === "heading").map((node) =>
      (node.content || []).map((child) => child.text || "").join(""),
    );
    return {
      blocks,
      texts,
      prevText: (doc.content || []).find((node) => node.id === "prev")?.content?.map((child) => child.text || "").join("") || "",
      nextText: (doc.content || []).find((node) => node.id === "next")?.content?.map((child) => child.text || "").join("") || "",
    };
  };

  const locate = (doc, point) => {
    for (const node of doc.content || []) {
      if (node.id === point.id) return { id: node.id, offset: point.offset };
      if (node.type === "paragraph" || node.type === "heading") {
        let offset = 0;
        for (const child of node.content || []) {
          const len = [...(child.text || "")].length;
          if (child.id === point.id) return { id: node.id, offset: offset + point.offset };
          offset += child.type === "text" ? len : child.type === "hardBreak" ? 1 : 0;
        }
      }
    }
    if (point.text) {
      const block = (doc.content || []).find((node) => (node.content || []).map((child) => child.text || "").join("") === point.text);
      return block ? { text: point.text, offset: point.offset } : point;
    }
    return point;
  };

  const locateCaret = (doc, point, expected) => {
    const found = locate(doc, point);
    if (expected && Object.prototype.hasOwnProperty.call(expected, "text")) {
      const block = (doc.content || []).find((node) => node.id === found.id);
      const text = (block?.content || []).map((child) => child.text || "").join("");
      return { text, offset: found.offset };
    }
    return { id: found.id, offset: found.offset };
  };

  const atomElement = (editor, node) => {
    const element = node?.nodeType === Node.TEXT_NODE ? node.parentElement : node;
    return element?.closest?.("[data-wys-id='atom'], figure[data-wys-id], hr[data-wys-id], [data-wys-atom]");
  };

  const readDomPoint = (editor, node, offset) => {
    const atom = atomElement(editor, node);
    if (atom && editor.contains(atom)) {
      const rects = atom.getClientRects();
      return { id: atom.dataset.wysId, offset: offset > 0 ? 1 : 0 };
    }
    const block = (node.nodeType === Node.TEXT_NODE ? node.parentElement : node)?.closest?.("p, h1, h2, h3, h4, h5, h6");
    if (block && editor.contains(block)) {
      const pre = document.createRange();
      pre.selectNodeContents(block);
      try {
        pre.setEnd(node, offset);
      } catch {
        return { id: block.dataset.wysId, offset: 0 };
      }
      return { id: block.dataset.wysId, offset: [...pre.toString()].length };
    }
    const selection = window.getSelection();
    if (selection && node === editor) {
      const child = editor.childNodes[Math.min(offset, editor.childNodes.length - 1)];
      const prev = editor.childNodes[offset - 1];
      if (child?.dataset?.wysId === "atom" || child?.matches?.("figure, hr, [data-wys-atom]")) {
        return { id: "atom", offset: 0 };
      }
      if (prev?.dataset?.wysId === "atom" || prev?.matches?.("figure, hr, [data-wys-atom]")) {
        return { id: "atom", offset: 1 };
      }
      if (child?.dataset?.wysId) return { id: child.dataset.wysId, offset: 0 };
      if (prev?.dataset?.wysId) {
        const text = prev.textContent || "";
        return { id: prev.dataset.wysId, offset: [...text].length };
      }
    }
    return { id: "prev", offset: 0 };
  };

  window.__atomSnapshot = (expectedCaret) => {
    const state = window.wys.controller.state;
    const summary = summarize(state.doc);
    const selection = window.getSelection();
    return {
      ...summary,
      caret: locateCaret(state.doc, state.selection.head, expectedCaret),
      selection: {
        anchor: locate(state.doc, state.selection.anchor),
        head: locate(state.doc, state.selection.head),
      },
      domCaret: selection && selection.rangeCount
        ? locateCaret(
            state.doc,
            readDomPoint(document.getElementById("editor"), selection.focusNode, selection.focusOffset),
            expectedCaret,
          )
        : { id: "prev", offset: 0 },
      domSelection: selection && selection.rangeCount
        ? {
            anchor: readDomPoint(document.getElementById("editor"), selection.anchorNode, selection.anchorOffset),
            head: readDomPoint(document.getElementById("editor"), selection.focusNode, selection.focusOffset),
          }
        : null,
    };
  };
}

