export function renderDocument(doc) {
  const html = (doc.content || []).map(renderNode).join("");
  return html || `<p data-wys-id="${escapeAttr(doc.id || "p1")}"><br></p>`;
}

function renderNode(node) {
  switch (node.type) {
    case "paragraph":
      return `<p data-wys-id="${escapeAttr(node.id)}">${renderInline(node) || "<br>"}</p>`;
    case "heading": {
      const level = Math.min(Math.max(node.level || 1, 1), 6);
      return `<h${level} data-wys-id="${escapeAttr(node.id)}">${renderInline(node) || "<br>"}</h${level}>`;
    }
    case "quote":
      return `<blockquote data-wys-id="${escapeAttr(node.id)}">${(node.content || []).map(renderNode).join("")}</blockquote>`;
    case "aside":
      return `<aside data-wys-id="${escapeAttr(node.id)}">${(node.content || []).map(renderNode).join("")}</aside>`;
    case "bulletList":
      return `<ul data-wys-id="${escapeAttr(node.id)}">${(node.content || []).map(renderNode).join("")}</ul>`;
    case "taskList":
      return `<ul data-wys-id="${escapeAttr(node.id)}" data-wys-list="task">${(node.content || []).map(renderNode).join("")}</ul>`;
    case "orderedList":
      return `<ol data-wys-id="${escapeAttr(node.id)}">${(node.content || []).map(renderNode).join("")}</ol>`;
    case "listItem":
      return `<li data-wys-id="${escapeAttr(node.id)}">${(node.content || []).map(renderNode).join("")}</li>`;
    case "taskItem": {
      const checked = node.checked ? " checked" : "";
      return `<li data-wys-id="${escapeAttr(node.id)}" data-wys-task=""><input type="checkbox" data-wys-task="" contenteditable="false"${checked}>${(node.content || []).map(renderNode).join("")}</li>`;
    }
    case "horizontalRule":
      return `<hr data-wys-id="${escapeAttr(node.id)}" contenteditable="false">`;
    case "image": {
      const caption = node.caption ? `<figcaption>${escapeHtml(node.caption)}</figcaption>` : "";
      return `<figure data-wys-id="${escapeAttr(node.id)}" contenteditable="false"><img src="${escapeAttr(node.src || "")}" alt="${escapeAttr(node.alt || "")}">${caption}</figure>`;
    }
    case "opaque":
      return `<div class="wys-atom" data-wys-id="${escapeAttr(node.id)}" data-wys-atom="" contenteditable="false">${escapeHtml(node.kind || "card")}</div>`;
    default:
      return `<div class="wys-atom" data-wys-id="${escapeAttr(node.id)}" data-wys-atom="" contenteditable="false">${escapeHtml(node.kind || node.type || "card")}</div>`;
  }
}

function renderInline(block) {
  return (block.content || []).map((child) => {
    if (child.type === "hardBreak") return `<br data-wys-id="${escapeAttr(child.id)}">`;
    if (child.type !== "text") return "";
    let html = escapeHtml(child.text || "");
    for (const mark of child.marks || []) {
      if (mark.type === "code") html = `<code>${html}</code>`;
      else if (mark.type === "bold") html = `<strong>${html}</strong>`;
      else if (mark.type === "italic") html = `<em>${html}</em>`;
      else if (mark.type === "underline") html = `<u>${html}</u>`;
      else if (mark.type === "strike") html = `<s>${html}</s>`;
      else if (mark.type === "link") html = `<a href="${escapeAttr(mark.href || "")}">${html}</a>`;
    }
    return `<span data-wys-id="${escapeAttr(child.id)}">${html}</span>`;
  }).join("");
}

function escapeHtml(text) {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function escapeAttr(text) {
  return escapeHtml(String(text)).replaceAll('"', "&quot;");
}
