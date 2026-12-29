(function () {
  'use strict';
  var D = JSON.parse(document.getElementById('diffs').textContent);
  var tip = document.getElementById('tip');
  var pos = document.getElementById('pos');
  // The current difference's description, apart from the card, which also
  // holds buttons and, once let go, what is pointed at.
  var desc = document.getElementById('desc');
  var cur = -1;
  // The mark the card is pinned to, and the differences the card holds.
  var pinned = null, card = [];

  // A finger points at nothing before it taps, so a tap only pins: a preview
  // first would, on iOS, take the tap for itself.
  var touch = window.matchMedia('(hover: none)');
  // Whether the card is docked at the bottom, as report.css decides.
  function docked() { return getComputedStyle(document.documentElement).getPropertyValue('--docked').trim() === '1'; }

  // Elements by difference number: every element whose data-d lists it.
  var at = D.map(function () { return []; });
  var marks = [].slice.call(document.querySelectorAll('[data-d]'));
  marks.forEach(function (el) {
    numbers(el).forEach(function (n) { at[n].push(el); });
  });
  var byId = Object.create(null);
  D.forEach(function (d, n) { byId[d.id] = n; });

  function numbers(el) {
    return el.getAttribute('data-d').split(' ').map(Number);
  }

  // The 서식 toggle: when off, formatting differences are not drawn,
  // stepped to, or described. `shown` lists the rest in report order.
  var formats = document.getElementById('fmtck');
  var shown = [];
  // Position and size count as formatting: the switch shows or hides both.
  // The 변경 표시 toggle is not asked here: it hides the marks, not the
  // differences, so slides, counts, and the search's scope stay as they are.
  function visible(n) { return formats.checked || !(D[n].format || D[n].geometry); }
  // The differences a mark answers to when pointed at: none while the marks
  // are off.
  var drawn = document.getElementById('drawn');
  function pointed(el) { return el && drawn.checked ? numbers(el).filter(visible) : []; }
  function filter() {
    shown = D.map(function (d, n) { return n; }).filter(visible);
    marks.forEach(function (e) {
      var list = numbers(e).filter(visible);
      e.classList.toggle('quiet', !list.length);
      // Drawn in the formatting tone when formatting is all it shows.
      var fmt = list.length > 0 && list.every(function (n) { return D[n].format; });
      e.classList.toggle('fmt', fmt);
      // In the position tone when position or size is all it shows, or all
      // besides formatting: neither is an edit of content.
      e.classList.toggle('geo', !fmt && list.length > 0 && list.every(function (n) { return D[n].format || D[n].geometry; }));
    });
    // Slides come and go first, so the tags are placed on those shown.
    hush();
    tag();
    if (cur >= 0 && !visible(cur)) {
      unpin();
      light([], 'cur');
    }
    // A pinned card drops what is now hidden, and its numbers follow.
    if (pinned) {
      card = card.filter(visible);
      fill(card, true);
      stay();
    }
    count();
  }
  // Each slide's count is of the differences shown. A changed slide with
  // none shown, its changes all formatting while that is hidden, is hushed:
  // listed faintly, and hidden with the unchanged slides.
  function hush() {
    var all = Object.create(null), on = Object.create(null);
    D.forEach(function (d, n) {
      all[d.pair] = (all[d.pair] || 0) + 1;
      if (visible(n)) on[d.pair] = (on[d.pair] || 0) + 1;
    });
    sections.forEach(function (s) {
      var link = links[s.id], n = on[s.id] || 0, quiet = !!all[s.id] && !n;
      s.classList.toggle('hushed', quiet);
      if (!link) return;
      link.classList.toggle('hushed', quiet);
      var c = link.querySelector('.n .c');
      if (c) c.textContent = n > (link.querySelector('.n .tone') ? 1 : 0) ? n : '';
    });
  }
  // The number tags. Every mark carries its differences' numbers among those
  // shown, the ones the stepper counts by: "4", "4 ~ 6" for a run, or
  // "4 외 2" where others come between.
  var tags = [];
  function label(list) {
    var first = shown.indexOf(list[0]) + 1, last = shown.indexOf(list[list.length - 1]) + 1;
    if (list.length === 1) return String(first);
    return last - first === list.length - 1 ? first + ' ~ ' + last : first + ' 외 ' + (list.length - 1);
  }
  function tag() {
    tags.forEach(function (t) { t.el.remove(); });
    tags = [];
    var tables = new Map();
    marks.forEach(function (mark) {
      var list = numbers(mark).filter(visible).sort(function (a, b) { return a - b; });
      if (!list.length) return;
      // A missing slide's frame is no place to number.
      if (mark.classList.contains('none')) return;
      var tone = mark.classList.contains('fmt') ? 'fmt' : mark.classList.contains('geo') ? 'geo' : mark.getAttribute('data-s');
      var t = el('span', 'tag tone ' + tone, label(list));
      t.setAttribute('aria-hidden', 'true');
      var frame = mark.closest('.frame');
      if (frame) {
        // Over the slide, where pointing at the tag is pointing at the mark.
        t.setAttribute('data-d', list.join(' '));
        var layer = frame.querySelector('.tags') || frame.appendChild(el('div', 'tags'));
        layer.appendChild(t);
      } else mark.insertBefore(t, mark.firstChild);
      tags.push({ el: t, mark: mark, frame: frame, list: list });
      // A table with no place on the slide numbers its cells in their text.
      if (frame && mark.classList.contains('cell')) {
        var table = mark.closest('.shape');
        tables.set(table, (tables.get(table) || []).concat(list));
      }
    });
    // A table with changed cells gets one tag for them all, over its corner.
    tables.forEach(function (list, table) {
      list = list.filter(function (n, i) { return list.indexOf(n) === i; }).sort(function (a, b) { return a - b; });
      table.classList.toggle('dense', list.length > 24);
      var first = D[list[0]].status;
      var t = el('span', 'tag tone ' + (list.every(function (n) { return D[n].status === first; }) ? first : 'changed'), label(list));
      t.setAttribute('aria-hidden', 'true');
      t.setAttribute('data-d', list.join(' '));
      table.closest('.frame').querySelector('.tags').appendChild(t);
      tags.push({ el: t, mark: table, frame: table.closest('.frame'), list: list, table: true });
    });
    layout();
    tagged();
  }
  // Each tag hangs at the left of its text or shape, level with its top, and
  // past any tag already there: further left, or below where the slide ends.
  // Where that leads far off or past the slide's foot, as on a small slide
  // full of changes, it takes the nearest free place instead.
  // A table's one tag lies over its corner; its cells' own tags are held back
  // until hovered or current, so a table of changed figures stays readable.
  // Everything is measured before anything moves.
  function layout() {
    var over = tags.filter(function (t) { return t.frame; });
    over.forEach(function (t) {
      t.r = t.mark.getBoundingClientRect();
      t.f = t.frame.getBoundingClientRect();
      t.w = t.el.offsetWidth;
      t.h = t.el.offsetHeight;
    });
    var kept = new Map();
    over.forEach(function (t) {
      var cell = t.mark.classList.contains('cell'), inside = cell || t.table || t.mark.classList.contains('slide');
      var x = t.r.left - t.f.left - (inside ? 1 : t.w + 4), y = t.r.top - t.f.top - (t.table ? t.h + 4 : 1);
      x = Math.max(0, Math.min(x, t.f.width - t.w - 2));
      y = Math.max(0, Math.min(y, t.f.height - t.h - 2));
      if (!kept.has(t.frame)) kept.set(t.frame, []);
      var others = kept.get(t.frame);
      var covered = function () {
        return others.filter(function (o) { return x < o.x + o.w && o.x < x + t.w && y < o.y + o.h && o.y < y + t.h; })[0];
      };
      var wx = x, wy = y;
      for (var hit = cell ? null : covered(); hit; hit = covered()) {
        if (hit.x - t.w - 2 >= 0) x = hit.x - t.w - 2;
        else y = hit.y + hit.h + 2;
      }
      if (y > t.f.height - t.h - 2 && y > wy || y - wy > 2 * (t.h + 2)) {
        var best = Infinity, bx = wx, by = wy;
        for (y = 0; y <= t.f.height - t.h - 2; y += 6) {
          for (x = 0; x <= t.f.width - t.w - 2; x += 6) {
            var far = Math.hypot(x - wx, y - wy);
            if (far < best && !covered()) best = far, bx = x, by = y;
          }
        }
        x = bx;
        y = by;
      }
      if (!cell) others.push({ x: x, y: y, w: t.w, h: t.h });
      t.el.style.left = x + 'px';
      t.el.style.top = y + 'px';
      t.el.classList.toggle('held', cell);
    });
  }
  // The tags of the hovered and the current difference show even when held.
  var hovered = [];
  function tagged() {
    tags.forEach(function (t) {
      var now = !t.table && t.list.indexOf(cur) >= 0;
      t.el.classList.toggle('cur', now);
      t.el.classList.toggle('on', now || t.list.some(function (n) { return hovered.indexOf(n) >= 0; }));
    });
  }
  // "n / total" among the differences shown; - before one is chosen.
  function count() {
    var i = shown.indexOf(cur);
    pos.textContent = shown.length ? (i < 0 ? '-' : i + 1) + ' / ' + shown.length : '차이 없음';
  }

  // `--head` is the height that stays on screen: docked, scrolling tucks what
  // is above the search away, or the whole header where it does not stick.
  var headed = 0;
  function head() {
    var header = document.querySelector('header'), root = document.documentElement.style;
    var tuck = docked() ? header.querySelector('.find').offsetTop - 8 : 0;
    headed = getComputedStyle(header).position === 'sticky' ? header.offsetHeight - tuck : 0;
    root.setProperty('--tuck', tuck + 'px');
    root.setProperty('--head', headed + 'px');
  }
  // The header grows a line when its parts wrap, a search's results included.
  head();
  new ResizeObserver(head).observe(document.querySelector('header'));
  var resizing = 0;
  window.addEventListener('resize', function () {
    cancelAnimationFrame(resizing);
    resizing = requestAnimationFrame(function () {
      head();
      layout();
      stay();
    });
  });
  // Folds, switches, and the panel move the slides under a pinned card.
  new ResizeObserver(function () { stay(); }).observe(document.getElementById('pairs'));

  function reveal(el) {
    for (var p = el; p; p = p.parentElement) {
      if (p.tagName !== 'DETAILS' || p.open) continue;
      p.open = true;
      // What opens during a search folds again after it.
      if (words) opened.push(p);
    }
  }

  // The card: what changed, as both values or as one text with the changed
  // words marked, built as text. Pointing at a mark previews it; a click or
  // a step pins it, with buttons to copy and close.
  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }
  function value(v) {
    return v == null || v === '' ? '(없음)' : v;
  }
  // Read out but not seen: what the strike and the tints say by sight.
  function spoken(text) { return el('span', 'spoken', text); }
  function both(v, side, cls) {
    var e = el('span', cls);
    e.appendChild(spoken(side));
    e.appendChild(document.createTextNode(value(v)));
    return e;
  }
  function where(d) {
    return (d.other && d.other.at) || (d.base && d.base.at);
  }
  // The texts to copy, by name: both sides, or the one they share.
  function sides(d) {
    var a = d.base && d.base.text, b = d.other && d.other.text;
    if (a == null && b == null) return [];
    return a === b ? [['내용', a]] : [['이전', a], ['이후', b]];
  }
  // A difference as plain text that reads on its own once pasted: where it
  // is, then everything the card says, with both texts in full.
  function written(n) {
    var d = D[n], at = where(d);
    var lines = ['[' + d.place + '] ' + d.kind + ' ' + d.label + (at ? ' - ' + at : '')];
    sides(d).forEach(function (s) { lines.push(s[0] + ': ' + value(s[1])); });
    if (d.dif) lines.push('차이: ' + d.dif.text, '증감률: ' + (d.dif.pct || '계산 불가 (이전 값 0)'));
    d.props.forEach(function (p) { lines.push(p[0] + ': 이전 ' + value(p[1]) + ', 이후 ' + value(p[2])); });
    return lines.join('\n');
  }
  // Copies, and says so on the card's last line and on the button.
  var saying = 0;
  function copy(text, what, button) {
    var area = button.closest('dialog') || tip;
    var said = area.querySelector('.tip-said');
    function say(ok) {
      clearTimeout(saying);
      [].forEach.call(area.querySelectorAll('.done'), function (b) { b.classList.remove('done'); });
      said.textContent = ok ? what + ' 복사됨' : '복사가 막혀 있습니다. 글자를 선택해 ' + (touch.matches ? '복사하세요.' : 'Ctrl+C를 누르세요.');
      button.classList.toggle('done', ok);
      stay();
      saying = setTimeout(function () {
        said.textContent = '';
        button.classList.remove('done');
      }, ok ? 1600 : 6000);
    }
    // Missing where the page is not trusted, as over plain http.
    if (!navigator.clipboard) return say(false);
    navigator.clipboard.writeText(text).then(function () { say(true); }, function () { say(false); });
  }
  // Every difference of the mark, those past the card's four included.
  function copyAll() {
    copy(card.map(written).join('\n\n'), card.length > 1 ? card.length + '건' : '전체', tip.querySelector('.tip-all'));
  }
  var COPY = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><g class="ask"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 5.5V4A1.5 1.5 0 0 0 9 2.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5"/></g><path class="ok" d="M3 8.5l3.2 3.2L13 5"/></svg>';
  var CLOSE = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8"/></svg>';
  function button(cls, icon, name, act) {
    var b = el('button', cls);
    b.type = 'button';
    b.innerHTML = icon;
    b.title = name;
    b.setAttribute('aria-label', name);
    b.onclick = act;
    return b;
  }
  // The button that copies one side, or nothing where that side has no text.
  function copier(side) {
    if (side[1] == null || side[1] === '') return document.createDocumentFragment();
    return button('tip-copy', COPY, side[0] + ' 복사', function () { copy(side[1], side[0], this); });
  }
  function describe(n, box, pin, index) {
    var d = D[n];
    var row = el('div', 'tip-diff tone ' + (d.format ? 'fmt' : d.geometry ? 'geo' : d.status));
    var title = el('div', 'tip-head');
    var i = index == null ? shown.indexOf(n) : index;
    if (i >= 0) title.appendChild(el('span', 'tag', i + 1));
    title.appendChild(el('span', 'tip-kind', d.kind));
    title.appendChild(el('span', 'tip-status', d.label));
    if (where(d)) title.appendChild(el('span', 'tip-at', where(d)));
    row.appendChild(title);
    var a = d.base && d.base.text, b = d.other && d.other.text;
    if (a != null || b != null) {
      var short = (a || '').length <= 24 && (b || '').length <= 24 && (a || '').indexOf('\n') < 0 && (b || '').indexOf('\n') < 0;
      if (short && a !== b && !d.merged) {
        var line = el('div', 'tip-values');
        [[a, '이전', 'tip-old'], [b, '이후', 'tip-new']].forEach(function (v) {
          var side = line.appendChild(el('span', 'tip-side'));
          side.appendChild(both(v[0], v[1] + ' ', v[2]));
          if (pin) side.appendChild(copier([v[1], v[0]]));
        });
        row.appendChild(line);
      } else if (d.merged) {
        // One text with the changed words in place. The spoken labels stand
        // in for the colours where only the text is read, and a changed line
        // break gets a sign, having no ink of its own to mark.
        var text = el('p', 'tip-merged');
        d.merged.forEach(function (m) {
          if (m[0] === 'same') return text.appendChild(document.createTextNode(m[1]));
          var old = m[0] === 'old';
          var edit = el(old ? 'del' : 'ins');
          edit.appendChild(spoken(old ? '[삭제: ' : '[추가: '));
          edit.appendChild(document.createTextNode((/^[ \t]+$/.test(m[1]) ? m[1].replace(/ /g, '␣').replace(/\t/g, '⇥') : m[1]).replace(/\n/g, old ? '↵' : '↵\n')));
          edit.appendChild(spoken(']'));
          text.appendChild(edit);
        });
        row.appendChild(text);
        // The two sides are woven into one here, so their buttons stand
        // under it, each for its whole text.
        if (pin) {
          var names = row.appendChild(el('div', 'tip-names'));
          sides(d).forEach(function (s) {
            names.appendChild(el('span', null, s[0])).appendChild(copier(s));
          });
        }
      } else {
        var grid = el('dl', 'tip-long');
        [['이전', a, 'tip-old'], ['이후', b, 'tip-new']].forEach(function (s) {
          var name = grid.appendChild(el('dt', null, s[0]));
          if (pin) name.appendChild(copier(s));
          grid.appendChild(el('dd', s[2], value(s[1])));
        });
        row.appendChild(grid);
      }
      if (d.dif) {
        // Both sides are one number: their difference and its rate.
        var dif = el('div', 'tip-dif');
        var by = dif.appendChild(el('span', null, '차이 '));
        by.appendChild(el('b', null, d.dif.text));
        var rate = dif.appendChild(el('span', null, '증감률 '));
        rate.appendChild(el('b', null, d.dif.pct || '계산 불가'));
        if (!d.dif.pct) rate.appendChild(document.createTextNode(' (이전 값 0)'));
        row.appendChild(dif);
      }
    }
    if (d.props.length) {
      var props = el('table', 'tip-props');
      d.props.forEach(function (p) {
        var tr = el('tr');
        tr.appendChild(el('th', null, p[0]));
        tr.appendChild(el('td', 'tip-old', p[1]));
        tr.appendChild(el('td', 'tip-new', p[2]));
        props.appendChild(tr);
      });
      row.appendChild(props);
    }
    box.appendChild(row);
  }
  // Use the same difference numbers, text and copy actions as the slide cards.
  var review = document.getElementById('review');
  function setupReview() {
    var pages = document.getElementById('review-pages');
    var side = document.getElementById('review-side');
    var form = document.getElementById('review-filter');
    var list = document.getElementById('review-list');
    var summary = document.getElementById('review-count');
    function reviewText() {
      var ranges = [];
      for (var part of pages.value.trim() ? pages.value.split(',') : []) {
        var match = /^\s*([1-9]\d*)\s*(?:-\s*([1-9]\d*))?\s*$/.exec(part);
        if (!match || Number(match[2]) < Number(match[1]) || !Number.isSafeInteger(Number(match[2] || match[1]))) {
          pages.setCustomValidity('슬라이드 번호나 범위를 입력하세요. 예: 1, 3-5');
          pages.reportValidity();
          return;
        }
        ranges.push([Number(match[1]), Number(match[2] || match[1])]);
      }
      list.replaceChildren();
      var groups = new Map(), total = 0;
      shown.forEach(function (n, i) {
        var d = D[n], at = d[side.value];
        if (!d.review || (ranges.length && (!at || !ranges.some(function (r) {
          return at.slide >= r[0] && at.slide <= r[1];
        })))) return;
        if (!groups.has(d.pair)) groups.set(d.pair, []);
        groups.get(d.pair).push([n, i]);
        total++;
      });
      summary.textContent = total ? '슬라이드 ' + groups.size + '장 · 문구 변경 ' + total + '건' : '문구 변경이 없습니다.';
      groups.forEach(function (items) {
        var group = list.appendChild(el('details'));
        group.appendChild(el('summary', null, D[items[0][0]].place + ' · ' + items.length + '건'));
        // Only create cards when their slide is opened.
        group.ontoggle = function () {
          if (!group.open || group.children.length > 1) return;
          items.forEach(function (item) { describe(item[0], group, true, item[1]); });
        };
        group.open = group === list.firstChild;
      });
      review.scrollTop = 0;
    }
    pages.oninput = function () { pages.setCustomValidity(''); };
    form.onsubmit = function (e) { e.preventDefault(); reviewText(); };
    form.onreset = function (e) {
      e.preventDefault();
      pages.value = '';
      pages.setCustomValidity('');
      reviewText();
    };
    document.getElementById('review-open').onclick = function () {
      unpin();
      review.showModal();
      reviewText();
    };
    document.getElementById('review-close').onclick = function () { review.close(); };
  }
  setupReview();
  function fill(list, pin) {
    tip.classList.toggle('pinned', !!pin);
    tip.textContent = '';
    if (pin) {
      tip.appendChild(el('div', 'tip-top')).appendChild(button('tip-close', CLOSE, '닫기 (Esc)', function () {
        var mark = pinned;
        unpin();
        mark.focus({ preventScroll: true });
      }));
    }
    list.slice(0, 4).forEach(function (n) { describe(n, tip, pin); });
    if (list.length > 4) tip.appendChild(el('div', 'tip-more', '외 ' + (list.length - 4) + '건'));
    if (pin) {
      var foot = tip.appendChild(el('div', 'tip-foot'));
      var all = foot.appendChild(button('tip-all', COPY, '전체 복사 (C)', copyAll));
      all.appendChild(el('span', null, '전체 복사'));
      all.appendChild(el('kbd', null, 'C'));
      foot.appendChild(el('span', 'tip-said')).setAttribute('role', 'status');
    }
    tip.hidden = false;
  }
  function put(anchor) {
    if (docked()) return void (tip.style.left = tip.style.top = '');
    var r = anchor.getBoundingClientRect();
    var w = tip.offsetWidth, h = tip.offsetHeight;
    var x = Math.min(Math.max(8, r.left), window.innerWidth - w - 8);
    var y = r.bottom + 8;
    if (y + h > window.innerHeight - 8) y = Math.max(headed + 8, r.top - h - 8);
    // On whole pixels: between them, Chromium drops the start of some
    // selections dragged from the card.
    tip.style.left = Math.round(x) + 'px';
    tip.style.top = Math.round(y) + 'px';
  }
  // A pinned card keeps to its mark without being built again, which would
  // drop a selection in it. It is let go once the mark is folded away or has
  // taken it off the screen, where it would only keep others from showing.
  // Docked, it is out of the way of the slides and stays until closed.
  function stay() {
    if (!pinned) return;
    if (!pinned.getClientRects().length) return unpin();
    put(pinned);
    if (docked()) return;
    var r = tip.getBoundingClientRect();
    if (r.bottom <= 0 || r.top >= window.innerHeight) unpin();
  }
  function hide() {
    tip.hidden = true;
    tip.classList.remove('pinned');
  }
  // Lets go of the current difference's card; stepping goes on from it.
  function unpin() {
    if (pinned) pinned.removeAttribute('aria-describedby');
    pinned = null;
    card = [];
    hide();
  }

  function light(list, cls) {
    [].forEach.call(document.querySelectorAll('.' + cls), function (e) { e.classList.remove(cls); });
    list.forEach(function (n) { at[n].forEach(function (e) { e.classList.add(cls); }); });
    if (cls === 'hov') hovered = list;
    tagged();
  }

  // The current difference: lit on both sides, centred, and described.
  // It is shown on the later deck unless the reader chose a mark on the
  // earlier one, or only the earlier one has it.
  function anchor(n) {
    var later = at[n].filter(function (e) { return e.closest('.pane.other') && !e.classList.contains('none'); });
    return later[0] || at[n][0];
  }
  // Docked, the room is what the header and the card leave. A step centres
  // both sides there, or the one described where both do not fit; a tapped
  // mark moves only if the card would cover it.
  function bring(first, n, step) {
    var top = headed + 8, bottom = tip.getBoundingClientRect().top - 8;
    var a = first.getBoundingClientRect(), from = a.top, to = a.bottom;
    if (!step && from >= top && to <= bottom) return;
    if (step) {
      at[n].forEach(function (e) {
        var r = e.getBoundingClientRect();
        if (!r.height || e.classList.contains('none')) return;
        from = Math.min(from, r.top);
        to = Math.max(to, r.bottom);
      });
      if (to - from > bottom - top) from = a.top, to = a.bottom;
    }
    window.scrollBy(0, to - from > bottom - top ? from - top : (from + to - top - bottom) / 2);
  }
  // A click pins all that its mark stands for, as pointing at it showed.
  function select(n, scroll, chosen, list) {
    if (n < 0 || n >= D.length || !visible(n)) return;
    cur = n;
    unspot();
    light([n], 'cur');
    count();
    var first = chosen || anchor(n);
    if (!first) return;
    reveal(first);
    at[n].forEach(reveal);
    var dock = docked();
    if (scroll && !dock) first.scrollIntoView({ block: 'center' });
    if (pinned) pinned.removeAttribute('aria-describedby');
    card = list || [n];
    fill(card, true);
    put(first);
    if (dock) bring(first, n, scroll);
    // What the card says, without its buttons.
    desc.textContent = [].map.call(tip.querySelectorAll('.tip-diff, .tip-more'), function (e) { return e.innerText; }).join('\n');
    first.setAttribute('aria-describedby', 'desc');
    first.focus({ preventScroll: true });
    pinned = first;
    var section = first.closest('section.pair');
    if (section) here(section);
  }
  // Where you are in the slide list: the slide of the current difference
  // while it is on screen, else the first slide to reach the reading line.
  var sections = [].slice.call(document.querySelectorAll('section.pair'));
  var links = Object.create(null);
  [].forEach.call(document.querySelectorAll('nav a'), function (a) { links[a.getAttribute('href').slice(1)] = a; });
  var place = null;
  // The match the search is on, until a difference is chosen.
  var spot = null;
  function here(section) {
    var link = links[section.id];
    // An unchanged slide the list does not show on its own: its run's line.
    if (link && !link.offsetHeight && link.closest('.run')) link = link.closest('.run').firstChild;
    if (!link || link === place) return;
    if (place) {
      place.classList.remove('here');
      place.removeAttribute('aria-current');
    }
    place = link;
    link.classList.add('here');
    link.setAttribute('aria-current', 'true');
    // Only the list scrolls, and a fold the reader closed stays closed.
    var nav = link.closest('nav'), r = link.getBoundingClientRect(), n = nav.getBoundingClientRect();
    if (r.height && (r.top < n.top || r.bottom > n.bottom)) nav.scrollTop += r.top - n.top - n.height / 2;
  }
  function follow() {
    var on = spot || pinned;
    var own = on && on.closest('section.pair'), r = own && on.getBoundingClientRect();
    if (own && r.bottom > 0 && r.top < window.innerHeight) return here(own);
    var line = window.innerHeight / 3;
    var now = sections.find(function (s) { return s.offsetHeight && s.getBoundingClientRect().bottom > line; });
    if (now) here(now);
  }
  // The shown difference `delta` places from the current one; from none,
  // or from one now hidden, the next one after it in report order.
  function step(delta) {
    var len = shown.length;
    if (!len || !drawn.checked) return;
    var i = shown.indexOf(cur);
    if (i < 0) {
      var after = shown.filter(function (n) { return n > cur; }).length;
      i = delta > 0 ? (len - after) % len : (len - after - 1 + len) % len;
    } else i = (i + delta + len) % len;
    select(shown[i], true);
  }
  // The first shown difference of each slide (and of the deck-wide
  // changes), in report order; a slide without any is passed over.
  function section(n) {
    return at[n][0] && at[n][0].closest('section.pair');
  }
  function stepSlide(delta) {
    var starts = shown.filter(function (n, i) { return !i || section(n) !== section(shown[i - 1]); });
    if (!starts.length || !drawn.checked) return;
    var i = starts.filter(function (n) { return n <= cur; }).length - 1;
    if (i < 0) i = delta > 0 ? 0 : starts.length - 1;
    else i = (i + delta + starts.length) % starts.length;
    select(starts[i], true);
  }
  document.getElementById('next').onclick = function () { step(1); };
  document.getElementById('prev').onclick = function () { step(-1); };
  document.getElementById('nextslide').onclick = function () { stepSlide(1); };
  document.getElementById('prevslide').onclick = function () { stepSlide(-1); };

  // The toggles' keys, by the physical key as below.
  var toggles = { KeyO: 'only', KeyE: 'expand', KeyH: 'drawn', KeyF: 'fmtck', KeyB: 'panel' };
  // A focused toggle (once clicked) takes no text, so it keeps the keys.
  function typing(t) { return t.isContentEditable || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || (t.tagName === 'INPUT' && t.type !== 'checkbox'); }
  document.addEventListener('keydown', function (e) {
    if (review.open) return;
    // Ctrl+B is the panel's key in other programs, so it answers here too.
    if (e.code === 'KeyB' && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey) {
      e.preventDefault();
      return panel.click();
    }
    // The search's scope changes from inside its field too, so its key is
    // one that types nothing.
    if (e.code === 'KeyC' && e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
      e.preventDefault();
      return within.click();
    }
    if (typing(e.target) || e.ctrlKey || e.metaKey || e.altKey) return;
    var k = e.key;
    // The physical key is read, so Caps Lock and a Korean input method do not
    // change it; Shift comes from the event.
    var go = e.shiftKey ? stepSlide : step;
    if (e.code === 'KeyJ') go(1);
    else if (e.code === 'KeyK') go(-1);
    else if (toggles[e.code] && !e.shiftKey) document.getElementById(toggles[e.code]).click();
    else if ((k === 'ArrowDown' || k === 'ArrowUp' || k === 'PageDown' || k === 'PageUp') && pinned && !tip.hidden && tip.scrollHeight > tip.clientHeight) {
      // A long pinned card scrolls from the keyboard.
      var line = k.indexOf('Page') === 0 ? tip.clientHeight - 24 : 40;
      tip.scrollBy(0, k === 'ArrowDown' || k === 'PageDown' ? line : -line);
    }
    else if (e.code === 'KeyC' && !e.shiftKey && pinned) copyAll();
    else if (e.code === 'Slash' && !e.shiftKey) query.select();
    else if (k === 'Escape') {
      if (words || waiting) {
        query.value = '';
        search();
      }
      unpin();
    }
    else return;
    e.preventDefault();
  });

  // Hover: the difference and its counterpart on the other side light up.
  document.addEventListener('mouseover', function (e) {
    if (touch.matches) return;
    var t = e.target.closest && e.target.closest('[data-d]');
    var list = pointed(t);
    if (list.length || hovered.length) light(list, 'hov');
    // A pinned card stays whatever the pointer crosses on its way there.
    if (pinned) return;
    if (!list.length) return hide();
    fill(list);
    put(t);
  });
  // A selection begun in the card keeps to it, however far the drag goes:
  // past an edge it ends at the nearest text inside. The browser would run it
  // through the slides, or back to the card's start, as the card comes last
  // in the page, and would scroll the page under it at the window's edge.
  // Both are undone each frame, before they are painted, as that scrolling
  // moves the selection without a mouse event.
  var drag = null;
  document.addEventListener('mousedown', function (e) {
    drag = null;
    // Only from the text: a button or the scrollbar leaves a selection be.
    if (e.button !== 0 || !e.target.closest('.tip-diff, .tip-more') || e.target.closest('button')) return;
    drag = { x: e.clientX, y: e.clientY, left: window.scrollX, top: window.scrollY };
    requestAnimationFrame(hold);
  });
  document.addEventListener('mousemove', function (e) {
    if (!drag) return;
    // Let go outside the window.
    if (!(e.buttons & 1)) return void (drag = null);
    drag.x = e.clientX;
    drag.y = e.clientY;
  });
  document.addEventListener('mouseup', function () {
    if (drag) drag.over = true;
  });
  function hold() {
    if (!drag || !pinned) return void (drag = null);
    if (window.scrollX !== drag.left || window.scrollY !== drag.top) {
      window.scrollTo(drag.left, drag.top);
      stay();
    }
    keep(drag.x, drag.y);
    if (drag.over) drag = null;
    else requestAnimationFrame(hold);
  }
  function keep(x, y) {
    var chosen = getSelection(), foot = tip.querySelector('.tip-foot');
    if (!tip.contains(chosen.anchorNode)) return;
    var r = tip.getBoundingClientRect(), end = foot.getBoundingClientRect().top;
    if (y < r.top) return chosen.extend(tip, 0);
    if (y >= end) return chosen.extend(tip, [].indexOf.call(tip.childNodes, foot));
    if (x >= r.left && x < r.right || !document.caretPositionFromPoint) return;
    // Clear of the rounded corners, and still left or right of the text.
    var to = document.caretPositionFromPoint(x < r.left ? r.left + 12 : r.right - 12, y);
    if (to && tip.contains(to.offsetNode)) chosen.extend(to.offsetNode, to.offset);
  }
  document.addEventListener('click', function (e) {
    var t = e.target.closest && e.target.closest('[data-d]');
    var list = pointed(t);
    if (!list.length) {
      // Empty space among the slides closes the card, unless the click only
      // ended a selection of text.
      if (pinned && e.target.closest('#pairs') && !e.target.closest('a, summary') && getSelection().isCollapsed) unpin();
      return;
    }
    // A number tag stands for its mark on the same slide.
    var pane = t.closest('.pane');
    select(list[0], false, at[list[0]].filter(function (e) { return e.closest('.pane') === pane; })[0], list);
  });
  window.addEventListener('scroll', function () {
    stay();
    follow();
  }, { passive: true });

  // Unchanged slides start hidden, or folded once shown. With only changed
  // slides shown there is nothing to unfold, so that toggle is off duty.
  var folds = [].slice.call(document.querySelectorAll('section.pair.same>details'));
  var only = document.getElementById('only'), expand = document.getElementById('expand');
  function unchanged() {
    // A search of everything looks in unchanged slides too, so for as long
    // as it lasts it decides what is listed, and both toggles wait.
    var all = !!words && !within.checked;
    document.body.classList.toggle('only-changes', only.checked && !all);
    document.body.classList.toggle('expanded', expand.checked || !!words);
    only.disabled = all;
    expand.disabled = only.checked || all;
    follow();
  }
  only.onchange = unchanged;
  expand.onchange = function () {
    folds.forEach(function (d) { d.open = expand.checked; });
    unchanged();
  };
  formats.onchange = function () {
    filter();
    if (words) search();
  };

  // The marks: off, the slides show as they are, and nothing steps to a
  // difference or describes one. On again, the current one is lit as before
  // and stepping goes on from it.
  function draw() {
    var on = drawn.checked;
    document.body.classList.toggle('unmarked', !on);
    [].forEach.call(document.querySelectorAll('.ride button'), function (b) { b.disabled = !on; });
    if (!on) {
      if (pinned) pinned.blur();
      unpin();
      light([], 'hov');
    }
    light(on && cur >= 0 && visible(cur) ? [cur] : [], 'cur');
    // Hidden tags have no size, so they are placed once they show.
    if (on) layout();
  }
  drawn.onchange = draw;

  // The panel: hidden, the slides take its width.
  var panel = document.getElementById('panel');
  panel.onclick = function () {
    var hidden = document.body.classList.toggle('no-panel');
    panel.setAttribute('aria-expanded', String(!hidden));
    layout();
  };

  // Search: every paragraph, on both decks, that has the words, or only
  // those that changed. Commas in figures do not matter, nor does case. The
  // matches are coloured in place, the list shows the slides that have them,
  // and Enter steps through them.
  var query = document.getElementById('find'), within = document.getElementById('findin'), found = document.getElementById('found');
  var words = '', hits = [], hit = -1, opened = [];
  // Each text as searched, read once: the decks' words never change.
  var texts = [].map.call(document.querySelectorAll('.para, ul.off .said'), function (e) { return { el: e, text: null }; });
  // The text as searched, and where each of its characters stands.
  function plain(root) {
    var walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT), chars = '', at = [];
    for (var node = walk.nextNode(); node; node = walk.nextNode()) {
      if (node.parentNode.closest('.tag')) continue;
      for (var i = 0; i < node.length; i++) {
        chars += node.data[i];
        at.push([node, i]);
      }
    }
    var out = '', map = [];
    for (var c = 0; c < chars.length; c++) {
      if (chars[c] === ',' && /\d/.test(chars[c - 1] || '') && /\d/.test(chars[c + 1] || '')) continue;
      var low = chars[c].toLowerCase();
      out += low.length === 1 ? low : chars[c];
      map.push(at[c]);
    }
    return { text: out, map: map };
  }
  // Text is changed where it is marked itself, or where the shape or slide
  // holding it came or went; one that only moved has the same text.
  function changed(e) {
    for (var p = e.closest('.d'); p; p = p.parentElement.closest('.d')) {
      if (p.classList.contains('quiet')) continue;
      if (p.matches('.para, .cell, li')) return true;
      if (numbers(p).some(function (n) { return D[n].status === 'added' || D[n].status === 'removed'; })) return true;
    }
    return false;
  }
  function paint(name, ranges) {
    if (!window.Highlight || !CSS.highlights) return;
    var lit = new Highlight();
    ranges.forEach(function (r) { lit.add(r); });
    CSS.highlights.set(name, lit);
  }
  function unspot() {
    if (!spot) return;
    spot.classList.remove('spot');
    spot = null;
    paint('spot', []);
  }
  // Typing searches once it pauses; whatever needs the result now asks for it.
  var waiting = 0, split = '';
  function later() {
    clearTimeout(waiting);
    waiting = setTimeout(search, 150);
  }
  function search() {
    clearTimeout(waiting);
    waiting = 0;
    var was = words;
    words = query.value.trim().toLowerCase().replace(/(\d),(?=\d)/g, '$1');
    document.body.classList.toggle('finding', !!words);
    hits = [];
    hit = -1;
    unspot();
    var old = 0, now = 0;
    if (words) texts.forEach(function (t) {
      if (t.text === null) t.text = plain(t.el).text;
      var i = t.text.indexOf(words);
      // A row the formatting toggle hides is not there to be found.
      if (i < 0 || t.el.closest('li.quiet') || within.checked && !changed(t.el)) return;
      var map = plain(t.el).map, pane = t.el.closest('.pane');
      for (; i >= 0; i = t.text.indexOf(words, i + words.length)) {
        var from = map[i], to = map[i + words.length - 1];
        // Static, as a live range would slow every later change to the page.
        hits.push({ el: t.el, range: new StaticRange({ startContainer: from[0], startOffset: from[1], endContainer: to[0], endOffset: to[1] + 1 }) });
        if (pane) pane.classList.contains('base') ? old++ : now++;
      }
    });
    // Sections, layouts, and themes belong to no slide of either deck.
    var rest = hits.length - old - now;
    split = '이전 ' + old + ', 이후 ' + now + (rest ? ', 전체 ' + rest : '');
    paint('found', hits.map(function (h) { return h.range; }));
    // The list: how many matches each slide has, and only those with any.
    [].forEach.call(document.querySelectorAll('nav .f'), function (e) { e.remove(); });
    var per = new Map();
    hits.forEach(function (h) {
      var s = h.el.closest('section.pair');
      per.set(s, (per.get(s) || 0) + 1);
    });
    sections.forEach(function (s) {
      var link = links[s.id], n = per.get(s);
      if (!link) return;
      link.classList.toggle('hit', !!n);
      if (n) link.appendChild(el('span', 'f', n));
    });
    // Slides the search unfolded fold again once it ends.
    if (was && !words) {
      opened.forEach(function (d) { d.open = expand.checked; });
      opened = [];
    }
    tally();
    unchanged();
  }
  function tally() {
    document.body.classList.toggle('matched', hits.length > 0);
    if (!words) return void (found.textContent = '');
    found.textContent = !hits.length ? '없음' : (hit < 0 ? '' : (hit + 1) + ' / ' + hits.length + '  ') + split;
  }
  function seek(delta) {
    if (waiting) search();
    if (!hits.length) return;
    hit = hit < 0 ? (delta > 0 ? 0 : hits.length - 1) : (hit + delta + hits.length) % hits.length;
    unspot();
    spot = hits[hit].el;
    reveal(spot);
    unpin();
    spot.classList.add('spot');
    paint('spot', [hits[hit].range]);
    spot.scrollIntoView({ block: 'center' });
    tally();
    follow();
  }
  if (touch.matches) query.placeholder = '검색';
  document.getElementById('nexthit').onclick = function () { seek(1); };
  document.getElementById('prevhit').onclick = function () { seek(-1); };
  query.oninput = later;
  within.onchange = search;
  var ended = false, ending = 0;
  query.addEventListener('compositionend', function () {
    if (ended) ending = setTimeout(function () { seek(1); }, 60);
    ended = false;
  });
  query.onkeydown = function (e) {
    // An Enter that ends a Korean syllable also searches. Some input methods
    // send a plain Enter after it, which then stands for both.
    if (e.isComposing) {
      ended = e.key === 'Enter' || e.code === 'Enter';
      return;
    }
    clearTimeout(ending);
    if (e.key === 'Enter') {
      seek(e.shiftKey ? -1 : 1);
      // Puts the on-screen keyboard away, off what was found.
      if (touch.matches) query.blur();
    }
    else if (e.key === 'Escape') {
      query.value = '';
      search();
      query.blur();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  filter();
  function fromHash() {
    var id;
    try { id = decodeURIComponent(location.hash.slice(1)); } catch (e) { return; }
    if (!id) return;
    if (id in byId) {
      if (!drawn.checked) drawn.click();
      if (!visible(byId[id])) formats.click();
      return select(byId[id], true);
    }
    var s = document.getElementById(id);
    if (!s) return;
    // A link to a slide the switches hide shows it: a hushed one with its
    // formatting, an unchanged one with the unchanged slides.
    if (!s.offsetHeight && s.classList.contains('hushed')) formats.click();
    if (!s.offsetHeight && only.checked) only.click();
    reveal(s.querySelector('details') || s);
  }
  // Formatting starts hidden, unless it is all that changed on the slides.
  function onSlides(n) { return D[n].pair !== 'objects'; }
  if (!shown.some(onSlides) && D.some(function (d, n) { return onSlides(n); })) {
    formats.checked = true;
    filter();
  }
  // The toggles' state as written, or as the browser kept it on reload.
  unchanged();
  draw();
  fromHash();
  follow();
  window.addEventListener('hashchange', fromHash);
})();
