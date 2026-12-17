(function () {
  'use strict';
  var D = JSON.parse(document.getElementById('diffs').textContent);
  var tip = document.getElementById('tip');
  var pos = document.getElementById('pos');
  // The current difference's description, apart from the tooltip, which
  // hovering refills with other differences.
  var desc = document.getElementById('desc');
  var cur = -1;
  var pinned = null;

  // Elements by difference number: every element whose data-d lists it.
  var at = D.map(function () { return []; });
  [].forEach.call(document.querySelectorAll('[data-d]'), function (el) {
    numbers(el).forEach(function (n) { at[n].push(el); });
  });
  var byId = Object.create(null);
  D.forEach(function (d, n) { byId[d.id] = n; });

  function numbers(el) {
    return el.getAttribute('data-d').split(' ').map(Number);
  }

  function head() {
    document.documentElement.style.setProperty('--head', document.querySelector('header').offsetHeight + 'px');
  }
  head();
  window.addEventListener('resize', head);

  function reveal(el) {
    for (var p = el; p; p = p.parentElement) {
      if (p.tagName === 'DETAILS') p.open = true;
    }
  }

  // The tooltip: what changed, as both values or as one text with the
  // changed words marked, built as text.
  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }
  function value(v) {
    return v == null || v === '' ? '—' : v;
  }
  function describe(n, box) {
    var d = D[n];
    var row = el('div', 'tip-diff s-' + d.status);
    var title = el('div', 'tip-head');
    title.appendChild(el('span', 'tip-kind', d.kind));
    title.appendChild(el('span', 'tip-status', d.label));
    var where = (d.other && d.other.at) || (d.base && d.base.at);
    if (where) title.appendChild(el('span', 'tip-at', where));
    title.appendChild(el('span', 'tip-n', (n + 1) + ' / ' + D.length));
    row.appendChild(title);
    var a = d.base && d.base.text, b = d.other && d.other.text;
    if (a != null || b != null) {
      var short = (a || '').length <= 24 && (b || '').length <= 24 && (a || '').indexOf('\n') < 0 && (b || '').indexOf('\n') < 0;
      if (short && a !== b) {
        var line = el('div', 'tip-values');
        line.appendChild(el('span', 'tip-old', value(a)));
        line.appendChild(el('span', 'tip-arrow', '→'));
        line.appendChild(el('span', 'tip-new', value(b)));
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
          edit.appendChild(el('span', 'spoken', old ? '[삭제: ' : '[추가: '));
          edit.appendChild(document.createTextNode(m[1].replace(/\n/g, old ? '↵' : '↵\n')));
          edit.appendChild(el('span', 'spoken', ']'));
          text.appendChild(edit);
        });
        row.appendChild(text);
      } else {
        var grid = el('dl', 'tip-long');
        grid.appendChild(el('dt', null, '이전'));
        grid.appendChild(el('dd', 'tip-old', value(a)));
        grid.appendChild(el('dt', null, '이후'));
        grid.appendChild(el('dd', 'tip-new', value(b)));
        row.appendChild(grid);
      }
      if (d.dif) {
        // Both sides are one number: their difference and its rate.
        var dif = el('div', 'tip-dif');
        var by = dif.appendChild(el('span', null, '차이 '));
        by.appendChild(el('b', null, d.dif.text));
        var rate = dif.appendChild(el('span', null, '증감률 '));
        rate.appendChild(el('b', null, d.dif.pct || '—'));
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
        tr.appendChild(el('td', 'tip-arrow', '→'));
        tr.appendChild(el('td', 'tip-new', p[2]));
        props.appendChild(tr);
      });
      row.appendChild(props);
    }
    box.appendChild(row);
  }
  function show(list, anchor, pin) {
    tip.classList.toggle('pinned', !!pin);
    tip.textContent = '';
    list.slice(0, 4).forEach(function (n) { describe(n, tip); });
    if (list.length > 4) tip.appendChild(el('div', 'tip-more', '외 ' + (list.length - 4) + '건'));
    tip.hidden = false;
    var r = anchor.getBoundingClientRect();
    var w = tip.offsetWidth, h = tip.offsetHeight;
    var x = Math.min(Math.max(8, r.left), window.innerWidth - w - 8);
    var y = r.bottom + 8;
    if (y + h > window.innerHeight - 8) y = Math.max(8, r.top - h - 8);
    tip.style.left = x + 'px';
    tip.style.top = y + 'px';
  }
  function hide() {
    tip.hidden = true;
    tip.classList.remove('pinned');
  }

  function light(list, cls) {
    [].forEach.call(document.querySelectorAll('.' + cls), function (e) { e.classList.remove(cls); });
    list.forEach(function (n) { at[n].forEach(function (e) { e.classList.add(cls); }); });
  }

  // The current difference: lit on both sides, centred, and described.
  function select(n, scroll) {
    if (n < 0 || n >= D.length) return;
    cur = n;
    light([n], 'cur');
    pos.textContent = (n + 1) + ' / ' + D.length;
    var first = at[n][0];
    if (!first) return;
    reveal(first);
    at[n].forEach(reveal);
    if (scroll) first.scrollIntoView({ block: 'center' });
    if (pinned) pinned.removeAttribute('aria-describedby');
    show([n], first, true);
    desc.textContent = tip.innerText;
    first.setAttribute('aria-describedby', 'desc');
    first.focus({ preventScroll: true });
    pinned = first;
    var section = first.closest('section.pair');
    if (section) {
      [].forEach.call(document.querySelectorAll('nav a.here'), function (a) { a.classList.remove('here'); });
      var link = document.querySelector('nav a[href="#' + section.id + '"]');
      if (link) {
        link.classList.add('here');
        reveal(link);
      }
    }
  }
  function step(delta) {
    if (!D.length) return;
    var n = cur < 0 ? (delta > 0 ? 0 : D.length - 1) : (cur + delta + D.length) % D.length;
    select(n, true);
  }
  // The first difference of each slide (and of the deck-wide changes), in
  // report order; a slide without differences is passed over.
  var starts = [];
  D.forEach(function (d, n) {
    if (!n || section(n) !== section(n - 1)) starts.push(n);
  });
  function section(n) {
    return at[n][0] && at[n][0].closest('section.pair');
  }
  function stepSlide(delta) {
    if (!starts.length) return;
    var i = starts.filter(function (n) { return n <= cur; }).length - 1;
    if (i < 0) i = delta > 0 ? 0 : starts.length - 1;
    else i = (i + delta + starts.length) % starts.length;
    select(starts[i], true);
  }
  document.getElementById('next').onclick = function () { step(1); };
  document.getElementById('prev').onclick = function () { step(-1); };

  document.addEventListener('keydown', function (e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    var k = e.key;
    // Shift is read from the event, so Caps Lock does not change the step.
    var letter = k.toLowerCase();
    var go = e.shiftKey ? stepSlide : step;
    if (letter === 'n' || letter === 'j') go(1);
    else if (letter === 'p' || letter === 'k') go(-1);
    else if ((k === 'ArrowDown' || k === 'ArrowUp' || k === 'PageDown' || k === 'PageUp') && pinned && !tip.hidden && tip.scrollHeight > tip.clientHeight) {
      // A long pinned tooltip scrolls from the keyboard.
      var line = k.indexOf('Page') === 0 ? tip.clientHeight - 24 : 40;
      tip.scrollBy(0, k === 'ArrowDown' || k === 'PageDown' ? line : -line);
    }
    else if (k === 'Escape') {
      if (pinned) pinned.removeAttribute('aria-describedby');
      pinned = null;
      hide();
    }
    else return;
    e.preventDefault();
  });

  // Hover: the difference and its counterpart on the other side light up.
  document.addEventListener('mouseover', function (e) {
    // Inside the tooltip, keep it as it is so long values can be scrolled.
    if (tip.contains(e.target)) return;
    var t = e.target.closest && e.target.closest('[data-d]');
    if (!t) {
      light([], 'hov');
      if (pinned) show([cur], pinned, true); else hide();
      return;
    }
    var list = numbers(t);
    light(list, 'hov');
    show(list, t);
  });
  document.addEventListener('click', function (e) {
    var t = e.target.closest && e.target.closest('[data-d]');
    if (t) select(numbers(t)[0], false);
  });
  window.addEventListener('scroll', function () {
    if (!tip.hidden && pinned) show([cur], pinned, true);
  }, { passive: true });

  // Unchanged slides and runs of them start folded.
  var folds = [].slice.call(document.querySelectorAll('section.pair.same>details,nav details.run'));
  document.getElementById('only').onchange = function (e) { document.body.classList.toggle('only-changes', e.target.checked); };
  document.getElementById('expand').onchange = function (e) { folds.forEach(function (d) { d.open = e.target.checked; }); };
  function fromHash() {
    var id;
    try { id = decodeURIComponent(location.hash.slice(1)); } catch (e) { return; }
    if (!id) return;
    if (id in byId) return select(byId[id], true);
    var s = document.getElementById(id);
    if (s) reveal(s.querySelector('details') || s);
    [].forEach.call(document.querySelectorAll('nav details.run a'), function (a) {
      if (a.getAttribute('href') === '#' + id) a.parentNode.open = true;
    });
  }
  fromHash();
  window.addEventListener('hashchange', fromHash);
})();
