// Search and colouring of the examples; the pages work without it as well.
(function () {
  "use strict";

  // ----- menu on a narrow window -------------------------------------------

  const menu = document.getElementById("menu");
  const button = document.getElementById("menu-button");
  button.addEventListener("click", function () {
    const open = menu.classList.toggle("open");
    button.setAttribute("aria-expanded", String(open));
    if (open) window.scrollTo(0, 0);
  });
  const current = menu.querySelector("[aria-current]");
  if (current && current.offsetTop > menu.clientHeight - 60) {
    menu.scrollTop = current.offsetTop - menu.clientHeight / 2;
  }

  // ----- search --------------------------------------------------------------

  const input = document.getElementById("search");
  const list = document.getElementById("results");
  const order = { function: 0, command: 0, class: 1, page: 1, topic: 2 };
  const entries = HELP_INDEX.map(function (e) {
    return { name: e[0], kind: e[1], text: e[2], url: e[3], low: e[0].toLowerCase(), lowText: e[2].toLowerCase() };
  });
  let active = -1;

  function score(entry, query, words) {
    const bare = entry.low.replace(/\(\)$/, "");
    if (bare === query) return 0;
    if (entry.low.startsWith(query)) return 10 + order[entry.kind];
    if (bare.replace(/^(hb_|ft_|xhb_|sx_)/, "").startsWith(query)) return 20 + order[entry.kind];
    if (entry.low.includes(query)) return 30 + order[entry.kind];
    let points = 40 + order[entry.kind];
    for (const word of words) {
      if (entry.low.includes(word)) continue;
      if (!entry.lowText.includes(word)) return -1;
      points += 10;
    }
    return points;
  }

  function find() {
    const query = input.value.trim().toLowerCase().replace(/\($|\(\)$/, "");
    list.textContent = "";
    active = -1;
    if (!query) { list.hidden = true; return; }
    const words = query.split(/\s+/);
    const found = [];
    for (const entry of entries) {
      const points = score(entry, query, words);
      if (points >= 0) found.push([points, entry]);
    }
    found.sort(function (a, b) {
      return a[0] - b[0] || a[1].low.length - b[1].low.length || (a[1].low < b[1].low ? -1 : 1);
    });
    for (const [, entry] of found.slice(0, 40)) {
      const link = document.createElement("a");
      link.href = entry.url;
      const name = document.createElement("b");
      name.textContent = entry.name;
      const kind = document.createElement("i");
      kind.textContent = entry.kind;
      link.append(name, kind);
      if (entry.text) {
        const text = document.createElement("span");
        text.textContent = entry.text;
        link.append(text);
      }
      const item = document.createElement("li");
      item.append(link);
      list.append(item);
    }
    if (!found.length) {
      const item = document.createElement("li");
      item.className = "none";
      item.textContent = "Nothing found. Try a part of the name, or see What is supported.";
      list.append(item);
    }
    list.hidden = false;
  }

  function move(step) {
    const links = list.querySelectorAll("a");
    if (!links.length) return;
    if (active >= 0) links[active].classList.remove("active");
    active = (active + step + links.length) % links.length;
    links[active].classList.add("active");
    links[active].scrollIntoView({ block: "nearest" });
  }

  input.addEventListener("input", find);
  input.addEventListener("focus", function () { if (input.value) find(); });
  input.addEventListener("keydown", function (event) {
    if (event.key === "ArrowDown") { move(1); event.preventDefault(); }
    else if (event.key === "ArrowUp") { move(-1); event.preventDefault(); }
    else if (event.key === "Enter") {
      const links = list.querySelectorAll("a");
      if (links.length) links[Math.max(active, 0)].click();
    } else if (event.key === "Escape") { list.hidden = true; input.blur(); }
  });
  list.addEventListener("click", function () { list.hidden = true; });
  document.addEventListener("click", function (event) {
    if (!event.target.closest(".search")) list.hidden = true;
  });
  document.addEventListener("keydown", function (event) {
    if (event.key === "/" && !/^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName)) {
      input.focus();
      input.select();
      event.preventDefault();
    }
  });

  // ----- colours of PRG examples ---------------------------------------------

  const words = "accept access alias all announce append assign begin box break browse case catch class clear close command " +
    "commit continue copy create data date default define delete descending do each else elseif end endcase endclass enddo endif " +
    "endsequence endswitch endtext endtry exit external extern field finally for from function get go goto if in include index " +
    "inherit inline init into local locate loop memvar menu method next nil otherwise pack parameters picture private procedure " +
    "prompt protected public read recall recover reindex relation release replace request return run say seek select sequence set " +
    "skip static step store super switch tag text throw to top try unlock use using valid var when while with zap";
  const keywords = new Set(words.split(" "));
  const token = /(\/\*[\s\S]*?\*\/|\/\/.*|&&.*|^[ \t]*\*.*$)|("[^"\n]*"|'[^'\n]*')|([A-Za-z_]\w*)/gm;
  for (const code of document.querySelectorAll('pre[data-lang="prg"] code')) {
    const text = code.textContent;
    const out = document.createDocumentFragment();
    let last = 0;
    for (const match of text.matchAll(token)) {
      const kind = match[1] ? "c" : match[2] ? "s" : keywords.has(match[3].toLowerCase()) && text[match.index + match[0].length] !== "(" ? "k" : "";
      if (!kind) continue;
      out.append(text.slice(last, match.index));
      const span = document.createElement("span");
      span.className = kind;
      span.textContent = match[0];
      out.append(span);
      last = match.index + match[0].length;
    }
    out.append(text.slice(last));
    code.replaceChildren(out);
  }
})();
