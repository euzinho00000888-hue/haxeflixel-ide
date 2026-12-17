// Realce de sintaxe mínimo (Haxe, XML, YAML, JSON/Markdown como texto) — sem dependências.
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const span = (c, s) => `<span class="tk-${c}">${esc(s)}</span>`;

const KW = new Set(('abstract break case cast catch class continue default do dynamic else enum extends extern final for function ' +
  'if implements import in inline interface macro new operator overload override package private public return static ' +
  'switch throw try typedef untyped using var while true false null this super from to is').split(' '));
const BUILTIN = new Set(['Int', 'Float', 'String', 'Bool', 'Void', 'Array', 'Map', 'Dynamic', 'Null', 'Std', 'Math']);

const HX = /(\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))|("(?:\\[\s\S]|[^"\\])*"?|'(?:\\[\s\S]|[^'\\])*'?)|(@:?[A-Za-z_]\w*)|(#(?:if|else|elseif|end|error)\b)|\b(0x[0-9a-fA-F]+|\d+\.?\d*(?:e[+-]?\d+)?)\b|\b([A-Za-z_]\w*)\b/g;

function haxe(src) {
  let out = '', last = 0, m;
  HX.lastIndex = 0;
  while ((m = HX.exec(src))) {
    out += esc(src.slice(last, m.index));
    last = HX.lastIndex;
    if (m[1] !== undefined) out += span('c', m[1]);
    else if (m[2] !== undefined) out += span('s', m[2]);
    else if (m[3] !== undefined) out += span('m', m[3]);
    else if (m[4] !== undefined) out += span('g', m[4]);
    else if (m[5] !== undefined) out += span('n', m[5]);
    else {
      const w = m[6];
      if (KW.has(w)) out += span('k', w);
      else if (BUILTIN.has(w) || /^[A-Z]/.test(w)) out += span('t', w);
      else if (src[last] === '(') out += span('f', w);
      else out += esc(w);
    }
  }
  return out + esc(src.slice(last));
}

const XML = /(<!--[\s\S]*?(?:-->|$))|(<\/?)([\w:.-]+)|("[^"]*"?)|([\w:.-]+)(?==)|(\/?>)/g;
function xml(src) {
  let out = '', last = 0, m;
  XML.lastIndex = 0;
  while ((m = XML.exec(src))) {
    out += esc(src.slice(last, m.index));
    last = XML.lastIndex;
    if (m[1] !== undefined) out += span('c', m[1]);
    else if (m[3] !== undefined) out += esc(m[2]) + span('k', m[3]);
    else if (m[4] !== undefined) out += span('s', m[4]);
    else if (m[5] !== undefined) out += span('a', m[5]);
    else out += esc(m[6]);
  }
  return out + esc(src.slice(last));
}

function yaml(src) {
  return src.split('\n').map((l) => {
    const c = l.match(/^(\s*)(#.*)$/);
    if (c) return esc(c[1]) + span('c', c[2]);
    const k = l.match(/^(\s*-?\s*)([\w.-]+)(:)(.*)$/);
    if (k) return esc(k[1]) + span('a', k[2]) + esc(k[3]) + esc(k[4]);
    return esc(l);
  }).join('\n');
}

export function langOf(path) {
  const ext = (path.split('.').pop() || '').toLowerCase();
  if (ext === 'hx' || ext === 'hxml' || ext === 'hxp') return 'haxe';
  if (ext === 'xml' || ext === 'html' || ext === 'svg') return 'xml';
  if (ext === 'yml' || ext === 'yaml') return 'yaml';
  return 'text';
}

export function highlight(src, lang) {
  // "\n" final garante que a última linha vazia ocupe altura igual à do textarea
  const body = lang === 'haxe' ? haxe(src) : lang === 'xml' ? xml(src) : lang === 'yaml' ? yaml(src) : esc(src);
  return body + '\n';
}
