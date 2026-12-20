import { test, expect } from "@playwright/test";

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await page.waitForFunction(() => window.wys && window.wys.controller);
});

test("host hooks mark reveal measure and note a block", async ({ page }) => {
  const result = await page.evaluate(() => {
    const { controller, view } = window.wys;
    controller.insertText("Hello world");
    view.reload();
    const id = controller.state.doc.content[0].id;
    view.allowsEditing = false;
    view.typeText("!");
    const afterType = controller.state.doc.content[0].content?.[0]?.text || "";
    view.markedBlockIDs = [id];
    view.reload();
    const marked = view.hasMarginMark(id);
    view.revealBlockID = id;
    view.revealMarkedBlock();
    const frames = view.blockFrames();
    controller.setSelection({
      anchor: { id, offset: 0 },
      head: { id, offset: 5 },
    });
    const note = view.noteSelection();
    view.noteSpans = [{ id: "n1", blockID: id, range: [0, 5] }];
    view.reload();
    return {
      afterType,
      marked,
      frame: frames[id] || null,
      note,
      painted: view.hasNotePaint("n1"),
    };
  });
  expect(result.afterType).toBe("Hello world");
  expect(result.marked).toBe(true);
  expect(result.frame).toBeTruthy();
  expect(result.note.quote).toBe("Hello");
  expect(result.painted).toBe(true);
});
