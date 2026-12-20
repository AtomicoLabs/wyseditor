import { test, expect } from "@playwright/test";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const sessionPath = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../../fixtures/sessions/essay.json",
);
const essay = JSON.parse(fs.readFileSync(sessionPath, "utf8"));

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await page.waitForFunction(() => window.wys && window.wys.controller);
  await page.evaluate(installHelpers);
  await page.locator("#editor").click();
});

test("essay session keeps document, core selection, and caret aligned", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);

  for (const [index, step] of essay.steps.entries()) {
    const expected = await page.evaluate((step) => window.__essayOracle(step), step);
    await applyView(page, step);
    const view = await page.evaluate(() => window.__essaySnapshot());
    expect(view.doc, `step ${index} ${JSON.stringify(step)} document`).toEqual(expected.doc);
    expect(view.selection, `step ${index} ${JSON.stringify(step)} core selection`).toEqual(expected.selection);
    expect(view.caret, `step ${index} ${JSON.stringify(step)} view caret`).toEqual(expected.caret);
    if (step.do === "backspace" && essay.steps[index - 1]?.do === "selectBlock" && essay.steps[index - 1]?.block === 4) {
      expect(view.caret, "deleting a full line keeps the caret on that line").toEqual({ block: 4, offset: 0 });
      expect(view.doc[0].text.startsWith("Z")).toBe(false);
    }
    if (step.do === "type" && step.text === "Z") {
      expect(view.doc[4].text).toBe("Z");
      expect(view.caret).toEqual({ block: 4, offset: 1 });
    }
    if (step.do === "backspace" && essay.steps[index - 1]?.do === "click" && essay.steps[index - 1]?.block === 7) {
      expect(view.doc.filter((block) => block.list === "bulletList").map((block) => block.text)).toEqual(["Row one"]);
      expect(view.doc.some((block) => block.text === "Row two" && block.list === "bulletList")).toBe(false);
    }
    if (step.do === "paste" && essay.steps[index - 1]?.do === "click" && essay.steps[index - 3]?.do === "cut") {
      expect(view.doc[8].text).toBe("thisCut  word.");
    }
    if (step.do === "undo" && essay.steps[index - 1]?.do === "type" && essay.steps[index - 1]?.text === "Undoable") {
      expect(view.doc.some((block) => block.text.includes("Undoable"))).toBe(false);
    }
  }
});

test("space moves the caret", async ({ page }) => {
  await page.keyboard.type("Hi");
  const before = await caretX(page);
  await page.keyboard.press("Space");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["Hi "]);
  expect(view.caret).toEqual({ block: 0, offset: 3 });
  expect(await caretX(page)).toBeGreaterThan(before);
});

test("return moves the caret onto the new paragraph", async ({ page }) => {
  await page.locator("#editor").focus();
  await page.keyboard.type("One");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Two");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["One", "Two"]);
  expect(view.caret).toEqual({ block: 1, offset: 3 });
});

test("backspace deletes at the caret", async ({ page }) => {
  await page.keyboard.type("Hi");
  await page.keyboard.press("Backspace");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["H"]);
  expect(view.caret).toEqual({ block: 0, offset: 1 });
});

test("deleting a full line keeps the caret on that line", async ({ page }) => {
  await page.keyboard.type("Alpha");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Bravo");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Charlie");
  await page.evaluate(() => window.wys.view.selectRange(1, 0, null));
  await page.keyboard.press("Backspace");
  let view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["Alpha", "", "Charlie"]);
  expect(view.caret).toEqual({ block: 1, offset: 0 });
  await page.keyboard.type("X");
  view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["Alpha", "X", "Charlie"]);
});

test("backspace at the start of a list row removes that row", async ({ page }) => {
  await page.keyboard.type("One");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Two");
  await page.getByRole("button", { name: "List" }).click();
  await page.evaluate(() => window.wys.view.placeCaret(1, 0));
  await page.keyboard.press("Backspace");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.filter((block) => block.list === "bulletList")).toEqual([]);
  expect(view.doc.map((block) => block.text)).toEqual(["One", "Two"]);
});

test("cut and paste moves the selected text", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.keyboard.type("Hello world");
  await page.evaluate(() => window.wys.view.selectRange(0, 6, 11));
  await page.keyboard.press("Meta+X");
  let view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc[0].text).toBe("Hello ");
  await page.evaluate(() => window.wys.view.placeCaret(0, 0));
  await page.keyboard.press("Meta+V");
  await page.waitForTimeout(50);
  view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["worldHello "]);
});

test("cut and paste restores a fully selected line", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.keyboard.type("Hello world");
  await page.keyboard.press("Meta+A");
  await page.keyboard.press("Meta+X");
  await page.keyboard.press("Meta+V");
  await page.waitForTimeout(50);
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual(["Hello world"]);
});

test("command z undoes the last typing burst", async ({ page }) => {
  await page.keyboard.type("Hello");
  await page.keyboard.press("Meta+Z");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc.map((block) => block.text)).toEqual([""]);
});

test("click places the caret so the next character inserts there", async ({ page }) => {
  await page.keyboard.type("Hello world");
  const point = await page.evaluate(() => {
    const text = document.querySelector("#editor span")?.firstChild;
    const range = document.createRange();
    range.setStart(text, 0);
    range.setEnd(text, 0);
    const rect = range.getBoundingClientRect();
    return { x: rect.x + 1, y: rect.y + rect.height / 2 };
  });
  await page.mouse.click(point.x, point.y);
  await page.keyboard.type("X");
  const view = await page.evaluate(() => window.__essaySnapshot());
  expect(view.doc[0].text).toBe("XHello world");
});

async function applyView(page, step) {
  if (["type", "enter", "backspace", "cut", "paste", "undo", "redo"].includes(step.do)) {
    await page.locator("#editor").focus();
  }
  if (step.do === "type") await page.keyboard.type(step.text);
  else if (step.do === "enter") await page.keyboard.press("Enter");
  else if (step.do === "backspace") await page.keyboard.press("Backspace");
  else if (step.do === "click") {
    await page.evaluate(({ block, offset }) => window.wys.view.placeCaret(block, offset), step);
  } else if (step.do === "select") {
    await page.evaluate(({ block, from, to }) => window.wys.view.selectRange(block, from, to), step);
  } else if (step.do === "selectBlock") {
    await page.evaluate(({ block }) => window.wys.view.selectRange(block, 0, null), step);
  } else if (step.do === "mark") {
    await page.getByRole("button", { name: step.mark === "bold" ? "Bold" : "Italic" }).click();
  } else if (step.do === "heading") {
    await page.getByRole("button", { name: "Heading" }).click();
  } else if (step.do === "list") {
    await page.getByRole("button", { name: "List" }).click();
  } else if (step.do === "cut") await page.keyboard.press("Meta+X");
  else if (step.do === "paste") {
    await page.keyboard.press("Meta+V");
    await page.waitForTimeout(50);
  }
  else if (step.do === "undo") await page.keyboard.press("Meta+Z");
  else if (step.do === "redo") await page.keyboard.press("Meta+Shift+Z");
}

async function caretX(page) {
  return page.evaluate(() => {
    const selection = window.getSelection();
    if (!selection || selection.rangeCount === 0) return 0;
    return selection.getRangeAt(0).getBoundingClientRect().x;
  });
}

function installHelpers() {
  const graphemes = (text) =>
    [...new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(text)].map((part) => part.segment);

  const topBlocks = (doc) => {
    const out = [];
    const walk = (nodes) => {
      for (const node of nodes || []) {
        if (node.type === "paragraph" || node.type === "heading") out.push(node);
        else if (node.content) walk(node.content);
      }
    };
    walk(doc.content);
    return out;
  };

  const blockText = (block) => (block.content || []).map((node) => node.text || "").join("");
  const blockLength = (block) => graphemes(blockText(block)).length;

  const pointInBlock = (block, offset) => {
    let remaining = offset;
    for (const child of block.content || []) {
      if (child.type !== "text") continue;
      const len = graphemes(child.text || "").length;
      if (remaining <= len) return { id: child.id, offset: remaining };
      remaining -= len;
    }
    if ((block.content || []).length === 0) return { id: block.id, offset: 0 };
    const last = [...block.content].reverse().find((child) => child.type === "text");
    return last
      ? { id: last.id, offset: graphemes(last.text || "").length }
      : { id: block.id, offset: 0 };
  };

  const locate = (doc, point) => {
    const blocks = topBlocks(doc);
    for (let i = 0; i < blocks.length; i += 1) {
      const block = blocks[i];
      if (block.id === point.id) return { block: i, offset: point.offset };
      let offset = 0;
      for (const child of block.content || []) {
        if (child.id === point.id) return { block: i, offset: offset + point.offset };
        offset += child.type === "text" ? graphemes(child.text || "").length : 0;
      }
    }
    return { block: 0, offset: 0 };
  };

  const summarizeDoc = (doc) => {
    const out = [];
    const walk = (nodes, list) => {
      for (const node of nodes || []) {
        if (node.type === "paragraph" || node.type === "heading") {
          out.push({
            type: node.type,
            level: node.level || null,
            text: blockText(node),
            list: list || null,
            runs: (node.content || [])
              .filter((child) => child.type === "text")
              .map((child) => ({
                text: child.text,
                marks: (child.marks || []).map((mark) => mark.type).sort(),
              })),
          });
        } else if (["bulletList", "orderedList", "taskList"].includes(node.type)) {
          walk(node.content, node.type);
        } else if (node.content) {
          walk(node.content, list);
        }
      }
    };
    walk(doc.content, null);
    return out;
  };

  const summarizeSelection = (doc, selection) => ({
    anchor: locate(doc, selection.anchor),
    head: locate(doc, selection.head),
  });

  const selectedText = (state) => {
    const start = locate(state.doc, state.selection.anchor);
    const end = locate(state.doc, state.selection.head);
    const blocks = topBlocks(state.doc);
    if (start.block === end.block) {
      const text = graphemes(blockText(blocks[start.block]));
      const from = Math.min(start.offset, end.offset);
      const to = Math.max(start.offset, end.offset);
      return text.slice(from, to).join("");
    }
    return "";
  };

  const readDomCaret = (editor) => {
    const selection = window.getSelection();
    if (!selection || selection.rangeCount === 0) return { block: -1, offset: -1 };
    const blocks = [...editor.querySelectorAll("p, h1, h2, h3, h4, h5, h6")];
    const locateDom = (node, offset) => {
      const blockEl = node.nodeType === Node.TEXT_NODE ? node.parentElement?.closest("p, h1, h2, h3, h4, h5, h6") : node.closest?.("p, h1, h2, h3, h4, h5, h6") || node;
      const block = blocks.indexOf(blockEl);
      if (block < 0) return { block: -1, offset: -1 };
      const pre = document.createRange();
      pre.selectNodeContents(blockEl);
      try {
        pre.setEnd(node, offset);
      } catch {
        return { block, offset: 0 };
      }
      return { block, offset: graphemes(pre.toString()).length };
    };
    return locateDom(selection.focusNode, selection.focusOffset);
  };

  window.__essayOracle = (step) => {
    if (!window.__oracle) window.__oracle = new window.wys.session.constructor();
    const session = window.__oracle;
    const apply = (command) => JSON.parse(session.apply(JSON.stringify(command)));
    const state = () => JSON.parse(session.state());
    if (step.do === "type") apply({ op: "insertText", text: step.text });
    else if (step.do === "enter") apply({ op: "split" });
    else if (step.do === "backspace") apply({ op: "deleteBackward" });
    else if (step.do === "click") {
      const point = pointInBlock(topBlocks(state().doc)[step.block], step.offset);
      apply({ op: "setSelection", selection: { anchor: point, head: point } });
    } else if (step.do === "select") {
      const block = topBlocks(state().doc)[step.block];
      apply({
        op: "setSelection",
        selection: { anchor: pointInBlock(block, step.from), head: pointInBlock(block, step.to) },
      });
    } else if (step.do === "selectBlock") {
      const block = topBlocks(state().doc)[step.block];
      apply({
        op: "setSelection",
        selection: { anchor: pointInBlock(block, 0), head: pointInBlock(block, blockLength(block)) },
      });
    } else if (step.do === "mark") apply({ op: "toggleMark", mark: step.mark });
    else if (step.do === "heading") apply({ op: "setBlock", block: "heading", level: 1 });
    else if (step.do === "list") apply({ op: "setBlock", block: "bulletList" });
    else if (step.do === "cut") {
      const current = state();
      let text = selectedText(current);
      const start = locate(current.doc, current.selection.anchor);
      const end = locate(current.doc, current.selection.head);
      if (text && start.offset === 0 && end.offset === blockLength(topBlocks(current.doc)[end.block]) && start.block === end.block) {
        text += "\n";
      }
      window.__clipboard = text;
      apply({ op: "deleteSelection" });
    } else if (step.do === "paste") apply({ op: "paste", text: window.__clipboard || "" });
    else if (step.do === "undo") apply({ op: "undo" });
    else if (step.do === "redo") apply({ op: "redo" });
    const next = state();
    const selection = summarizeSelection(next.doc, next.selection);
    return { doc: summarizeDoc(next.doc), selection, caret: selection.head };
  };

  window.__essaySnapshot = () => {
    const state = window.wys.controller.state;
    const selection = summarizeSelection(state.doc, state.selection);
    return {
      doc: summarizeDoc(state.doc),
      selection,
      caret: readDomCaret(document.getElementById("editor")),
    };
  };
}
